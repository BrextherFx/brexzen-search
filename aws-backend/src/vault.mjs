import { DeleteUserCommand } from '@aws-sdk/client-cognito-identity-provider';
import {
  DeleteObjectCommand,
  DeleteObjectsCommand,
  GetObjectCommand,
  HeadObjectCommand,
  ListObjectsV2Command,
  PutObjectCommand,
} from '@aws-sdk/client-s3';
import { getSignedUrl as defaultGetSignedUrl } from '@aws-sdk/s3-request-presigner';
import {
  DeleteCommand,
  GetCommand,
  PutCommand,
  QueryCommand,
} from '@aws-sdk/lib-dynamodb';
import {
  errorResponse,
  getCognito,
  getDdb,
  getS3,
  jsonResponse,
  parseJsonBody,
  pkForUser,
  requireAuthSub,
} from './common.mjs';

export function createVaultHandler(deps = {}) {
  const ddb = deps.ddb || getDdb();
  const s3 = deps.s3 || getS3();
  const cognito = deps.cognito || getCognito();
  const signUrl = deps.getSignedUrl || defaultGetSignedUrl;
  const tableName = deps.tableName || process.env.SYNC_TABLE_NAME;
  const bucketName = deps.bucketName || process.env.VAULT_BUCKET_NAME;
  const maxBytes = Number(deps.maxBytes || process.env.MAX_VAULT_BYTES || 52_428_800);

  return async function handler(event) {
    try {
      const sub = requireAuthSub(event);
      const method = event?.requestContext?.http?.method || event?.httpMethod || 'GET';
      const path = event?.rawPath || event?.requestContext?.http?.path || '';
      const pk = pkForUser(sub);

      if (method === 'GET' && path.endsWith('/v1/sync/head')) {
        const res = await ddb.send(new GetCommand({
          TableName: tableName,
          Key: { PK: pk, SK: 'SYNC#META' },
        }));
        if (!res.Item) {
          return jsonResponse(200, { hasVault: false, revision: 0 });
        }
        return jsonResponse(200, {
          hasVault: true,
          revision: res.Item.revision,
          keyId: res.Item.keyId,
          deviceId: res.Item.deviceId,
          deviceName: res.Item.deviceName,
          updatedUtc: res.Item.updatedUtc,
        });
      }

      if (path.startsWith('/v1/sync/devices')) {
        if (method === 'GET') {
          const res = await ddb.send(new QueryCommand({
            TableName: tableName,
            KeyConditionExpression: 'PK = :pk AND begins_with(SK, :prefix)',
            ExpressionAttributeValues: {
              ':pk': pk,
              ':prefix': 'DEVICE#',
            },
          }));
          const devices = (res.Items || []).map((item) => ({
            deviceId: item.deviceId,
            deviceName: item.deviceName,
            platform: item.platform,
            engine: item.engine,
            lastSeenUtc: item.lastSeenUtc,
          }));
          return jsonResponse(200, { devices });
        }
        if (method === 'POST') {
          const body = parseJsonBody(event);
          const deviceId = String(body.deviceId || '').trim().slice(0, 96);
          if (!deviceId) {
            return jsonResponse(400, { error: 'deviceId is required' });
          }
          const deviceName = String(body.deviceName || 'Brexzen Device').slice(0, 96);
          const platform = String(body.platform || 'unknown').slice(0, 32);
          const engine = String(body.engine || 'unknown').slice(0, 32);
          const nowIso = new Date().toISOString();
          const ttlEpoch = Math.floor(Date.now() / 1000) + 30 * 86400;
          await ddb.send(new PutCommand({
            TableName: tableName,
            Item: {
              PK: pk,
              SK: `DEVICE#${deviceId}`,
              deviceId,
              deviceName,
              platform,
              engine,
              lastSeenUtc: nowIso,
              ttlEpoch,
            },
          }));
          return jsonResponse(200, { recorded: true, lastSeenUtc: nowIso });
        }
        if (method === 'DELETE') {
          const deviceId = decodeURIComponent(path.split('/').pop() || '').trim();
          if (!deviceId) {
            return jsonResponse(400, { error: 'Missing deviceId' });
          }
          await ddb.send(new DeleteCommand({
            TableName: tableName,
            Key: { PK: pk, SK: `DEVICE#${deviceId}` },
          }));
          return jsonResponse(200, { revoked: true, deviceId });
        }
      }

      if (method === 'GET' && path.endsWith('/v1/sync/vault')) {
        const res = await ddb.send(new GetCommand({
          TableName: tableName,
          Key: { PK: pk, SK: 'SYNC#META' },
        }));
        if (!res.Item) {
          return jsonResponse(200, {
            revision: 0,
            hasVault: false,
          });
        }
        const downloadUrl = await signUrl(
          s3,
          new GetObjectCommand({ Bucket: bucketName, Key: res.Item.s3Key }),
          { expiresIn: 90 },
        );
        return jsonResponse(200, {
          hasVault: true,
          revision: res.Item.revision,
          keyId: res.Item.keyId,
          payloadSha256B64: res.Item.payloadSha256B64,
          ciphertextBytes: res.Item.ciphertextBytes,
          deviceId: res.Item.deviceId,
          deviceName: res.Item.deviceName,
          updatedUtc: res.Item.updatedUtc,
          downloadUrl,
        });
      }

      if (method === 'POST' && path.endsWith('/v1/sync/vault/upload-url')) {
        const body = parseJsonBody(event);
        const expectedRevision = Number(body.expectedRevision ?? 0);
        const ciphertextBytes = Number(body.ciphertextBytes ?? 0);
        const payloadSha256B64 = String(body.payloadSha256B64 || '').trim();
        const keyId = String(body.keyId || '').trim();
        if (!Number.isInteger(expectedRevision) || expectedRevision < 0) {
          return jsonResponse(400, { error: 'Invalid expectedRevision' });
        }
        if (!Number.isInteger(ciphertextBytes) || ciphertextBytes <= 0 || ciphertextBytes > maxBytes) {
          return jsonResponse(400, { error: `ciphertextBytes must be 1..${maxBytes}` });
        }
        if (payloadSha256B64.length < 32 || !keyId) {
          return jsonResponse(400, { error: 'payloadSha256B64 and keyId are required' });
        }

        const cur = await ddb.send(new GetCommand({
          TableName: tableName,
          Key: { PK: pk, SK: 'SYNC#META' },
        }));
        const currentRevision = cur.Item?.revision ?? 0;
        if (currentRevision !== expectedRevision) {
          return jsonResponse(409, {
            error: 'Revision conflict: another device pushed a newer snapshot',
            latestRevision: currentRevision,
          });
        }

        const nextRevision = expectedRevision + 1;
        const objectKey = `users/${sub}/revisions/r${nextRevision}-${crypto.randomUUID()}.brexenc`;
        const uploadUrl = await signUrl(
          s3,
          new PutObjectCommand({
            Bucket: bucketName,
            Key: objectKey,
            ContentType: 'application/json',
          }),
          { expiresIn: 120 },
        );

        return jsonResponse(200, {
          nextRevision,
          objectKey,
          uploadUrl,
        });
      }

      if (method === 'POST' && path.endsWith('/v1/sync/vault/commit')) {
        const body = parseJsonBody(event);
        const expectedRevision = Number(body.expectedRevision ?? 0);
        const nextRevision = expectedRevision + 1;
        const objectKey = String(body.objectKey || '').trim();
        const keyId = String(body.keyId || '').trim();
        const payloadSha256B64 = String(body.payloadSha256B64 || '').trim();
        const deviceId = String(body.deviceId || '').slice(0, 96);
        const deviceName = String(body.deviceName || '').slice(0, 96);

        if (!objectKey.startsWith(`users/${sub}/revisions/`) || !objectKey.endsWith('.brexenc')) {
          return jsonResponse(403, { error: 'Invalid objectKey prefix for authenticated user' });
        }

        const head = await s3.send(new HeadObjectCommand({
          Bucket: bucketName,
          Key: objectKey,
        }));
        const actualSize = Number(head.ContentLength || 0);
        if (actualSize <= 0 || actualSize > maxBytes) {
          await s3.send(new DeleteObjectCommand({ Bucket: bucketName, Key: objectKey }));
          return jsonResponse(400, { error: 'Uploaded vault object outside permitted size limits' });
        }

        const updatedUtc = new Date().toISOString();
        try {
          await ddb.send(new PutCommand({
            TableName: tableName,
            Item: {
              PK: pk,
              SK: 'SYNC#META',
              revision: nextRevision,
              s3Key: objectKey,
              keyId,
              payloadSha256B64,
              ciphertextBytes: actualSize,
              deviceId,
              deviceName,
              updatedUtc,
            },
            ConditionExpression:
              expectedRevision === 0
                ? 'attribute_not_exists(PK)'
                : 'attribute_exists(PK) AND revision = :expectedRev',
            ...(expectedRevision === 0
              ? {}
              : { ExpressionAttributeValues: { ':expectedRev': expectedRevision } }),
          }));
        } catch (err) {
          if (err?.name === 'ConditionalCheckFailedException') {
            await s3.send(new DeleteObjectCommand({ Bucket: bucketName, Key: objectKey })).catch(() => {});
          }
          throw err;
        }

        return jsonResponse(200, {
          committed: true,
          revision: nextRevision,
          updatedUtc,
        });
      }

      if (method === 'DELETE' && path.endsWith('/v1/sync/account')) {
        const prefix = `users/${sub}/`;
        let token;
        do {
          const listed = await s3.send(new ListObjectsV2Command({
            Bucket: bucketName,
            Prefix: prefix,
            ContinuationToken: token,
          }));
          const keys = (listed.Contents || []).map((obj) => ({ Key: obj.Key }));
          if (keys.length > 0) {
            await s3.send(new DeleteObjectsCommand({
              Bucket: bucketName,
              Delete: { Objects: keys, Quiet: true },
            }));
          }
          token = listed.IsTruncated ? listed.NextContinuationToken : undefined;
        } while (token);

        await Promise.all([
          ddb.send(new DeleteCommand({ TableName: tableName, Key: { PK: pk, SK: 'ENVELOPE#v1' } })),
          ddb.send(new DeleteCommand({ TableName: tableName, Key: { PK: pk, SK: 'SECQA#v1' } })),
          ddb.send(new DeleteCommand({ TableName: tableName, Key: { PK: pk, SK: 'SYNC#META' } })),
        ]);

        const authHeader = event?.headers?.authorization || event?.headers?.Authorization || '';
        const accessToken = authHeader.replace(/^Bearer\s+/i, '').trim();
        if (accessToken) {
          await cognito.send(new DeleteUserCommand({ AccessToken: accessToken })).catch(() => {});
        }
        return jsonResponse(200, { deleted: true });
      }

      return jsonResponse(404, { error: 'Unknown vault route' });
    } catch (err) {
      return errorResponse(err);
    }
  };
}

export const handler = createVaultHandler();
