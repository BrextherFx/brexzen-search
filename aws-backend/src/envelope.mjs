import crypto from 'node:crypto';
import { GetCommand, PutCommand } from '@aws-sdk/lib-dynamodb';
import { errorResponse, getDdb, jsonResponse, parseJsonBody, pkForUser, requireAuthSub } from './common.mjs';

const FORBIDDEN_PLAINTEXT_KEYS = new Set([
  'masterPassphrase',
  'passphrase',
  'recoveryCode',
  'saveCode',
  'userSaveCode',
  'dek',
  'dekB64',
  'plaintext',
  'answer1',
  'answer2',
  'answers',
]);

export function validateZeroKnowledgeEnvelope(env) {
  if (!env || typeof env !== 'object' || Array.isArray(env)) {
    return 'Envelope must be a JSON object';
  }
  for (const key of Object.keys(env)) {
    if (FORBIDDEN_PLAINTEXT_KEYS.has(key)) {
      return `Zero-knowledge violation: server refuses forbidden plaintext field '${key}'`;
    }
  }
  if (env.version !== 1) return 'Envelope version must equal 1';
  if (!env.keyId || typeof env.keyId !== 'string' || env.keyId.length > 64) {
    return 'Invalid keyId';
  }
  const kdf = env.kdf;
  if (!kdf || String(kdf.alg || '').toLowerCase() !== 'argon2id') {
    return 'Envelope kdf.alg must be argon2id';
  }
  if (
    kdf.memoryKib < 4096 || kdf.memoryKib > 262144 ||
    kdf.iterations < 1 || kdf.iterations > 16 ||
    kdf.parallelism < 1 || kdf.parallelism > 8
  ) {
    return 'KDF parameters out of safe bounds';
  }
  const requiredB64 = [
    'passphraseSaltB64',
    'passphraseWrappedDekB64',
    'recoverySaltB64',
    'recoveryWrappedDekB64',
  ];
  for (const field of requiredB64) {
    if (typeof env[field] !== 'string' || env[field].length < 16 || env[field].length > 512) {
      return `Missing or invalid ${field}`;
    }
  }
  return null;
}

export function validateSecurityQuestionsBundle(secqa) {
  if (!secqa || typeof secqa !== 'object' || Array.isArray(secqa)) {
    return 'Security questions payload must be a JSON object';
  }
  for (const key of Object.keys(secqa)) {
    if (FORBIDDEN_PLAINTEXT_KEYS.has(key)) {
      return `Zero-knowledge violation: server refuses plaintext answer field '${key}'`;
    }
  }
  if (!Array.isArray(secqa.questions) || secqa.questions.length < 2 || secqa.questions.length > 3) {
    return 'Must provide 2 or 3 security questions';
  }
  for (const q of secqa.questions) {
    if (typeof q !== 'string' || q.trim().length < 5 || q.length > 200) {
      return 'Each security question must be 5-200 characters';
    }
  }
  if (!secqa.kdf || String(secqa.kdf.alg || '').toLowerCase() !== 'argon2id') {
    return 'Security question kdf.alg must be argon2id';
  }
  for (const f of ['qaSaltB64', 'qaVerifyHashB64', 'qaWrappedDekB64']) {
    if (typeof secqa[f] !== 'string' || secqa[f].length < 16 || secqa[f].length > 512) {
      return `Missing or invalid ${f}`;
    }
  }
  return null;
}

function timingSafeStrEq(a, b) {
  const ab = Buffer.from(String(a || ''), 'utf8');
  const bb = Buffer.from(String(b || ''), 'utf8');
  return ab.length === bb.length && ab.length > 0 && crypto.timingSafeEqual(ab, bb);
}

export function createEnvelopeHandler(deps = {}) {
  const ddb = deps.ddb || getDdb();
  const tableName = deps.tableName || process.env.SYNC_TABLE_NAME;

  return async function handler(event) {
    try {
      const sub = requireAuthSub(event);
      const method = event?.requestContext?.http?.method || event?.httpMethod || 'GET';
      const path = event?.rawPath || event?.requestContext?.http?.path || '';
      const pk = pkForUser(sub);

      if (path.endsWith('/v1/sync/secqa')) {
        if (method === 'GET') {
          const res = await ddb.send(new GetCommand({
            TableName: tableName,
            Key: { PK: pk, SK: 'SECQA#v1' },
          }));
          if (!res.Item) {
            return jsonResponse(404, { error: 'Security questions not configured' });
          }
          const { questions, qaSaltB64, kdf, updatedUtc } = res.Item.secqa;
          return jsonResponse(200, {
            configured: true,
            questions,
            qaSaltB64,
            kdf,
            updatedUtc,
          });
        }
        if (method === 'PUT') {
          const body = parseJsonBody(event);
          const secqa = body.secqa || body;
          const validationErr = validateSecurityQuestionsBundle(secqa);
          if (validationErr) {
            return jsonResponse(400, { error: validationErr });
          }
          const updatedUtc = new Date().toISOString();
          await ddb.send(new PutCommand({
            TableName: tableName,
            Item: {
              PK: pk,
              SK: 'SECQA#v1',
              secqa: {
                questions: secqa.questions.map((q) => q.trim()),
                qaSaltB64: secqa.qaSaltB64,
                qaVerifyHashB64: secqa.qaVerifyHashB64,
                qaWrappedDekB64: secqa.qaWrappedDekB64,
                kdf: secqa.kdf,
                updatedUtc,
              },
              updatedUtc,
            },
          }));
          return jsonResponse(200, { saved: true, updatedUtc });
        }
      }

      if (method === 'POST' && path.endsWith('/v1/sync/secqa/verify')) {
        const body = parseJsonBody(event);
        const providedHash = String(body.qaVerifyHashB64 || '');
        const res = await ddb.send(new GetCommand({
          TableName: tableName,
          Key: { PK: pk, SK: 'SECQA#v1' },
        }));
        if (!res.Item) {
          return jsonResponse(404, { error: 'Security questions not configured' });
        }
        const stored = res.Item.secqa;
        if (!timingSafeStrEq(providedHash, stored.qaVerifyHashB64)) {
          return jsonResponse(403, { error: 'Security question answers do not match' });
        }
        return jsonResponse(200, {
          verified: true,
          qaSaltB64: stored.qaSaltB64,
          qaWrappedDekB64: stored.qaWrappedDekB64,
          kdf: stored.kdf,
        });
      }

      if (method === 'GET' && path.endsWith('/v1/sync/envelope')) {
        const res = await ddb.send(new GetCommand({
          TableName: tableName,
          Key: { PK: pk, SK: 'ENVELOPE#v1' },
        }));
        if (!res.Item) {
          return jsonResponse(404, { error: 'Key envelope not initialized' });
        }
        return jsonResponse(200, { envelope: res.Item.envelope });
      }

      if (method === 'PUT' && path.endsWith('/v1/sync/envelope')) {
        const body = parseJsonBody(event);
        const envelope = body.envelope || body;
        const validationErr = validateZeroKnowledgeEnvelope(envelope);
        if (validationErr) {
          return jsonResponse(400, { error: validationErr });
        }

        const expectedKeyId = typeof body.expectedKeyId === 'string' ? body.expectedKeyId : null;
        const cmd = {
          TableName: tableName,
          Item: {
            PK: pk,
            SK: 'ENVELOPE#v1',
            envelope,
            updatedUtc: new Date().toISOString(),
          },
        };
        if (expectedKeyId) {
          cmd.ConditionExpression = 'attribute_exists(PK) AND envelope.keyId = :expectedKeyId';
          cmd.ExpressionAttributeValues = { ':expectedKeyId': expectedKeyId };
        }
        await ddb.send(new PutCommand(cmd));
        return jsonResponse(200, { saved: true, keyId: envelope.keyId });
      }

      return jsonResponse(405, { error: 'Method Not Allowed' });
    } catch (err) {
      return errorResponse(err);
    }
  };
}

export const handler = createEnvelopeHandler();
