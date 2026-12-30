import { DynamoDBClient } from '@aws-sdk/client-dynamodb';
import { DynamoDBDocumentClient } from '@aws-sdk/lib-dynamodb';
import { S3Client } from '@aws-sdk/client-s3';
import { CognitoIdentityProviderClient } from '@aws-sdk/client-cognito-identity-provider';

const MAX_BODY_CHARS = 256 * 1024;

let cachedDdb = null;
let cachedS3 = null;
let cachedCognito = null;

export function getDdb() {
  if (!cachedDdb) {
    cachedDdb = DynamoDBDocumentClient.from(new DynamoDBClient({}), {
      marshallOptions: { removeUndefinedValues: true },
    });
  }
  return cachedDdb;
}

export function getS3() {
  if (!cachedS3) {
    cachedS3 = new S3Client({});
  }
  return cachedS3;
}

export function getCognito() {
  if (!cachedCognito) {
    cachedCognito = new CognitoIdentityProviderClient({});
  }
  return cachedCognito;
}

export function jsonResponse(statusCode, payload) {
  return {
    statusCode,
    headers: {
      'content-type': 'application/json; charset=utf-8',
      'cache-control': 'no-store',
      'x-content-type-options': 'nosniff',
    },
    body: JSON.stringify(payload),
  };
}

export function parseJsonBody(event) {
  if (!event?.body) return {};
  const raw = event.isBase64Encoded
    ? Buffer.from(event.body, 'base64').toString('utf8')
    : String(event.body);
  if (raw.length > MAX_BODY_CHARS) {
    const err = new Error('Request JSON body exceeds 256 KiB limit');
    err.statusCode = 413;
    throw err;
  }
  if (!raw.trim()) return {};
  try {
    return JSON.parse(raw);
  } catch {
    const err = new Error('Invalid JSON body');
    err.statusCode = 400;
    throw err;
  }
}

export function requireAuthSub(event) {
  const sub = event?.requestContext?.authorizer?.jwt?.claims?.sub;
  if (!sub || typeof sub !== 'string' || !/^[a-zA-Z0-9_-]{8,128}$/.test(sub)) {
    const err = new Error('Unauthorized');
    err.statusCode = 401;
    throw err;
  }
  return sub;
}

export function pkForUser(sub) {
  return `USER#${sub}`;
}

export function errorResponse(err) {
  const status = Number.isInteger(err?.statusCode)
    ? err.statusCode
    : err?.name === 'ConditionalCheckFailedException'
      ? 409
      : err?.name === 'NotAuthorizedException' || err?.name === 'UserNotConfirmedException'
        ? 401
        : err?.name === 'UsernameExistsException'
          ? 409
          : err?.name === 'InvalidPasswordException' || err?.name === 'CodeMismatchException'
            ? 400
            : 500;
  return jsonResponse(status, {
    error: status === 500 ? 'Internal server error' : (err?.message || 'Request failed'),
    code: err?.name || 'Error',
  });
}
