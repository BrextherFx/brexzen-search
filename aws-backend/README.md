# Brexzen Search Zero-Knowledge AWS Cloud Sync Backend

Serverless AWS backend for syncing **User Profiles, Member ID Cards, Saved Passwords, AI API Keys, Spaces, Pins, Bookmarks, History, Notes/Decks, Settings, and Shield/Veil Rules** across Windows, Linux, and Android.

## Security Model (Zero-Knowledge E2EE)
1. **Authentication (`Amazon Cognito`):** Email + 12+ char password handles identity & short-lived JWT tokens.
2. **Encryption (`On-Device Only`):** Each client creates a 256-bit Data Encryption Key (`DEK`) wrapped twice:
   - **`Argon2id` (64 MiB)** over the user's **Master Passphrase** -> `passphraseWrappedDekB64`
   - **`HKDF-SHA256`** over the **`BREX-XXXX-...` User Save Code** -> `recoveryWrappedDekB64`
3. **Server Blindness:** `envelope.mjs` rejects any payload containing plaintext passphrase/code/DEK fields, and `BrexVaultBucket` stores only gzip + **AES-256-GCM** encrypted ciphertext (`.brexenc`) uploaded directly via short-lived S3 presigned URLs.

## Deploy to AWS
```bash
cd aws-backend
npm install --omit=dev
sam build
sam deploy --guided
```
Paste the outputted **`SyncApiUrl`** into **Brexzen Search -> Settings -> Cloud Sync**.

## Run Unit Tests
```bash
cd aws-backend
npm test
```
