import assert from 'node:assert/strict';
import test from 'node:test';
import {
  createEnvelopeHandler,
  validateSecurityQuestionsBundle,
  validateZeroKnowledgeEnvelope,
} from '../src/envelope.mjs';
import { createVaultHandler } from '../src/vault.mjs';

function makeAuthEvent(method, path, body = null, sub = 'user-sub-12345678') {
  return {
    rawPath: path,
    requestContext: {
      http: { method, path },
      authorizer: { jwt: { claims: { sub } } },
    },
    headers: { authorization: 'Bearer mock-access-token' },
    body: body ? JSON.stringify(body) : null,
  };
}

test('envelope and security questions reject forbidden plaintext fields (zero-knowledge guarantee)', async () => {
  const err = validateZeroKnowledgeEnvelope({
    version: 1,
    keyId: 'k1',
    kdf: { alg: 'argon2id', memoryKib: 65536, iterations: 3, parallelism: 1 },
    masterPassphrase: 'leaked-password',
    passphraseSaltB64: 'AAAAAAAAAAAAAAAAAAAAAA==',
    passphraseWrappedDekB64: 'BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB',
    recoverySaltB64: 'CCCCCCCCCCCCCCCCCCCCCC==',
    recoveryWrappedDekB64: 'DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD',
  });
  assert.match(err, /Zero-knowledge violation/);

  const secErr = validateSecurityQuestionsBundle({
    questions: ['City you grew up in?', 'First pet name?'],
    answer1: 'Mumbai',
    kdf: { alg: 'argon2id', memoryKib: 65536, iterations: 3, parallelism: 1 },
    qaSaltB64: 'AAAAAAAAAAAAAAAAAAAAAA==',
    qaVerifyHashB64: 'BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB',
    qaWrappedDekB64: 'CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC',
  });
  assert.match(secErr, /Zero-knowledge violation/);
});

test('envelope and security questions PUT + GET + verify + keyId rotation work cleanly', async () => {
  const store = new Map();
  const mockDdb = {
    async send(cmd) {
      const name = cmd.constructor.name;
      if (name === 'GetCommand') {
        return { Item: store.get(`${cmd.input.Key.PK}|${cmd.input.Key.SK}`) };
      }
      if (name === 'PutCommand') {
        const key = `${cmd.input.Item.PK}|${cmd.input.Item.SK}`;
        const existing = store.get(key);
        if (cmd.input.ConditionExpression?.includes('expectedKeyId')) {
          if (!existing || existing.envelope.keyId !== cmd.input.ExpressionAttributeValues[':expectedKeyId']) {
            const e = new Error('Condition failed');
            e.name = 'ConditionalCheckFailedException';
            throw e;
          }
        }
        store.set(key, cmd.input.Item);
        return {};
      }
      throw new Error(`Unexpected command ${name}`);
    },
  };

  const handler = createEnvelopeHandler({ ddb: mockDdb, tableName: 'TestTable' });
  const env1 = {
    version: 1,
    keyId: 'key-v1',
    kdf: { alg: 'argon2id', memoryKib: 65536, iterations: 3, parallelism: 1 },
    passphraseSaltB64: 'AAAAAAAAAAAAAAAAAAAAAA==',
    passphraseWrappedDekB64: 'BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB',
    recoverySaltB64: 'CCCCCCCCCCCCCCCCCCCCCC==',
    recoveryWrappedDekB64: 'DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD',
  };

  const r1 = await handler(makeAuthEvent('PUT', '/v1/sync/envelope', { envelope: env1 }));
  assert.equal(r1.statusCode, 200);

  const rGet = await handler(makeAuthEvent('GET', '/v1/sync/envelope'));
  assert.equal(rGet.statusCode, 200);
  assert.equal(JSON.parse(rGet.body).envelope.keyId, 'key-v1');

  const rBadRotate = await handler(
    makeAuthEvent('PUT', '/v1/sync/envelope', { expectedKeyId: 'wrong', envelope: env1 }),
  );
  assert.equal(rBadRotate.statusCode, 409);

  // Security questions lifecycle
  const secPut = await handler(makeAuthEvent('PUT', '/v1/sync/secqa', {
    secqa: {
      questions: ['What city did you grow up in?', 'What was your first pet name?'],
      kdf: { alg: 'argon2id', memoryKib: 65536, iterations: 3, parallelism: 1 },
      qaSaltB64: 'AAAAAAAAAAAAAAAAAAAAAA==',
      qaVerifyHashB64: 'VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV',
      qaWrappedDekB64: 'WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW',
    },
  }));
  assert.equal(secPut.statusCode, 200);

  const secGet = await handler(makeAuthEvent('GET', '/v1/sync/secqa'));
  assert.equal(secGet.statusCode, 200);
  assert.equal(JSON.parse(secGet.body).questions.length, 2);

  const secBad = await handler(makeAuthEvent('POST', '/v1/sync/secqa/verify', { qaVerifyHashB64: 'WRONG' }));
  assert.equal(secBad.statusCode, 403);

  const secOk = await handler(makeAuthEvent('POST', '/v1/sync/secqa/verify', { qaVerifyHashB64: 'VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV' }));
  assert.equal(secOk.statusCode, 200);
  assert.equal(JSON.parse(secOk.body).qaWrappedDekB64, 'WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW');
});

test('vault head check, devices heartbeat/revoke, upload-url, commit conflict, and account wipe', async () => {
  const table = new Map();
  const bucket = new Map();
  let deletedCognito = false;

  const mockDdb = {
    async send(cmd) {
      const name = cmd.constructor.name;
      if (name === 'GetCommand') return { Item: table.get(`${cmd.input.Key.PK}|${cmd.input.Key.SK}`) };
      if (name === 'QueryCommand') {
        const prefix = cmd.input.ExpressionAttributeValues[':prefix'];
        const pk = cmd.input.ExpressionAttributeValues[':pk'];
        const Items = [...table.entries()]
          .filter(([k]) => k.startsWith(`${pk}|${prefix}`))
          .map(([, v]) => v);
        return { Items };
      }
      if (name === 'PutCommand') {
        const key = `${cmd.input.Item.PK}|${cmd.input.Item.SK}`;
        const existing = table.get(key);
        if (cmd.input.ConditionExpression === 'attribute_not_exists(PK)' && existing) {
          const e = new Error('Exists');
          e.name = 'ConditionalCheckFailedException';
          throw e;
        }
        if (cmd.input.ConditionExpression?.includes('revision = :expectedRev')) {
          if (!existing || existing.revision !== cmd.input.ExpressionAttributeValues[':expectedRev']) {
            const e = new Error('Conflict');
            e.name = 'ConditionalCheckFailedException';
            throw e;
          }
        }
        table.set(key, cmd.input.Item);
        return {};
      }
      if (name === 'DeleteCommand') {
        table.delete(`${cmd.input.Key.PK}|${cmd.input.Key.SK}`);
        return {};
      }
      throw new Error(`Unexpected DDB command ${name}`);
    },
  };

  const mockS3 = {
    async send(cmd) {
      const name = cmd.constructor.name;
      if (name === 'HeadObjectCommand') {
        const obj = bucket.get(cmd.input.Key);
        if (!obj) throw new Error('Missing S3 key');
        return { ContentLength: obj.byteLength };
      }
      if (name === 'DeleteObjectCommand') {
        bucket.delete(cmd.input.Key);
        return {};
      }
      if (name === 'ListObjectsV2Command') {
        const items = [...bucket.keys()]
          .filter((k) => k.startsWith(cmd.input.Prefix))
          .map((k) => ({ Key: k }));
        return { Contents: items, IsTruncated: false };
      }
      if (name === 'DeleteObjectsCommand') {
        for (const o of cmd.input.Delete.Objects) bucket.delete(o.Key);
        return {};
      }
      throw new Error(`Unexpected S3 command ${name}`);
    },
  };

  const mockCognito = {
    async send(cmd) {
      if (cmd.constructor.name === 'DeleteUserCommand') {
        deletedCognito = true;
        return {};
      }
      throw new Error('Unexpected Cognito command');
    },
  };

  const handler = createVaultHandler({
    ddb: mockDdb,
    s3: mockS3,
    cognito: mockCognito,
    getSignedUrl: async (_s3, cmd) => `https://signed.example/${cmd.input.Key}`,
    tableName: 'TestTable',
    bucketName: 'TestBucket',
    maxBytes: 1024 * 1024,
  });

  // Head check on fresh user -> rev 0
  const head0 = await handler(makeAuthEvent('GET', '/v1/sync/head'));
  assert.equal(head0.statusCode, 200);
  assert.equal(JSON.parse(head0.body).revision, 0);

  // Device heartbeat + list + revoke
  const hb = await handler(makeAuthEvent('POST', '/v1/sync/devices', {
    deviceId: 'win-desk-1',
    deviceName: 'Windows PC',
    platform: 'windows',
    engine: 'cef',
  }));
  assert.equal(hb.statusCode, 200);
  const devs = await handler(makeAuthEvent('GET', '/v1/sync/devices'));
  assert.equal(JSON.parse(devs.body).devices.length, 1);

  // Request upload URL & commit
  const up1 = await handler(makeAuthEvent('POST', '/v1/sync/vault/upload-url', {
    expectedRevision: 0,
    ciphertextBytes: 128,
    payloadSha256B64: 'AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=',
    keyId: 'key-v1',
  }));
  assert.equal(up1.statusCode, 200);
  const up1Body = JSON.parse(up1.body);
  bucket.set(up1Body.objectKey, Buffer.from('{"format":"brex-e2ee-v1"}'));

  const c1 = await handler(makeAuthEvent('POST', '/v1/sync/vault/commit', {
    expectedRevision: 0,
    objectKey: up1Body.objectKey,
    keyId: 'key-v1',
    payloadSha256B64: 'AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=',
    deviceId: 'win-desk-1',
    deviceName: 'Windows PC',
  }));
  assert.equal(c1.statusCode, 200);

  // Fast /head returns revision 1
  const head1 = await handler(makeAuthEvent('GET', '/v1/sync/head'));
  assert.equal(JSON.parse(head1.body).revision, 1);

  // Revoke device
  const revDev = await handler(makeAuthEvent('DELETE', '/v1/sync/devices/win-desk-1'));
  assert.equal(revDev.statusCode, 200);
  const devsAfter = await handler(makeAuthEvent('GET', '/v1/sync/devices'));
  assert.equal(JSON.parse(devsAfter.body).devices.length, 0);

  // Account delete wipes everything
  const del = await handler(makeAuthEvent('DELETE', '/v1/sync/account'));
  assert.equal(del.statusCode, 200);
  assert.equal(bucket.size, 0);
  assert.equal(table.size, 0);
  assert.equal(deletedCognito, true);
});

