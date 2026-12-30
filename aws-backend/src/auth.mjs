import {
  ConfirmForgotPasswordCommand,
  ConfirmSignUpCommand,
  ForgotPasswordCommand,
  InitiateAuthCommand,
  ResendConfirmationCodeCommand,
  SignUpCommand,
} from '@aws-sdk/client-cognito-identity-provider';
import { errorResponse, getCognito, jsonResponse, parseJsonBody } from './common.mjs';

function cleanEmail(raw) {
  const email = String(raw || '').trim().toLowerCase();
  if (!email || !email.includes('@') || email.length > 254) {
    const err = new Error('Valid email is required');
    err.statusCode = 400;
    throw err;
  }
  return email;
}

function cleanPassword(raw) {
  const pw = String(raw || '');
  if (pw.length < 12 || pw.length > 256) {
    const err = new Error('Account password must be 12-256 characters');
    err.statusCode = 400;
    throw err;
  }
  return pw;
}

export function createAuthHandler(deps = {}) {
  const cognito = deps.cognito || getCognito();
  const clientId = deps.clientId || process.env.USER_POOL_CLIENT_ID;

  return async function handler(event) {
    try {
      const path = event?.rawPath || event?.requestContext?.http?.path || '';
      const body = parseJsonBody(event);

      if (path.endsWith('/auth/register')) {
        const email = cleanEmail(body.email);
        const password = cleanPassword(body.password);
        const res = await cognito.send(new SignUpCommand({
          ClientId: clientId,
          Username: email,
          Password: password,
          UserAttributes: [{ Name: 'email', Value: email }],
        }));
        return jsonResponse(201, {
          userSub: res.UserSub,
          confirmed: Boolean(res.UserConfirmed),
          destination: res.CodeDeliveryDetails?.Destination || email,
        });
      }

      if (path.endsWith('/auth/confirm')) {
        const email = cleanEmail(body.email);
        const code = String(body.code || '').trim();
        if (!code) {
          return jsonResponse(400, { error: 'Verification code is required' });
        }
        await cognito.send(new ConfirmSignUpCommand({
          ClientId: clientId,
          Username: email,
          ConfirmationCode: code,
        }));
        return jsonResponse(200, { confirmed: true });
      }

      if (path.endsWith('/auth/resend')) {
        const email = cleanEmail(body.email);
        await cognito.send(new ResendConfirmationCodeCommand({
          ClientId: clientId,
          Username: email,
        }));
        return jsonResponse(200, { sent: true });
      }

      if (path.endsWith('/auth/login')) {
        const email = cleanEmail(body.email);
        const password = cleanPassword(body.password);
        const res = await cognito.send(new InitiateAuthCommand({
          AuthFlow: 'USER_PASSWORD_AUTH',
          ClientId: clientId,
          AuthParameters: {
            USERNAME: email,
            PASSWORD: password,
          },
        }));
        const auth = res.AuthenticationResult || {};
        return jsonResponse(200, {
          idToken: auth.IdToken,
          accessToken: auth.AccessToken,
          refreshToken: auth.RefreshToken,
          expiresIn: auth.ExpiresIn || 3600,
        });
      }

      if (path.endsWith('/auth/refresh')) {
        const refreshToken = String(body.refreshToken || '').trim();
        if (!refreshToken) {
          return jsonResponse(400, { error: 'refreshToken is required' });
        }
        const res = await cognito.send(new InitiateAuthCommand({
          AuthFlow: 'REFRESH_TOKEN_AUTH',
          ClientId: clientId,
          AuthParameters: { REFRESH_TOKEN: refreshToken },
        }));
        const auth = res.AuthenticationResult || {};
        return jsonResponse(200, {
          idToken: auth.IdToken,
          accessToken: auth.AccessToken,
          expiresIn: auth.ExpiresIn || 3600,
        });
      }

      if (path.endsWith('/auth/forgot-password')) {
        const email = cleanEmail(body.email);
        const res = await cognito.send(new ForgotPasswordCommand({
          ClientId: clientId,
          Username: email,
        }));
        return jsonResponse(200, {
          sent: true,
          destination: res.CodeDeliveryDetails?.Destination || email,
        });
      }

      if (path.endsWith('/auth/confirm-forgot-password')) {
        const email = cleanEmail(body.email);
        const code = String(body.code || '').trim();
        const newPassword = cleanPassword(body.newPassword);
        if (!code) {
          return jsonResponse(400, { error: 'Verification OTP code is required' });
        }
        await cognito.send(new ConfirmForgotPasswordCommand({
          ClientId: clientId,
          Username: email,
          ConfirmationCode: code,
          Password: newPassword,
        }));
        return jsonResponse(200, { reset: true });
      }

      return jsonResponse(404, { error: 'Unknown auth route' });
    } catch (err) {
      return errorResponse(err);
    }
  };
}

export const handler = createAuthHandler();
