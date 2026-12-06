# AGENTS.md — Instructions for AI Coding Agents

## 1. Role

You are implementing Relay Desktop, a Windows desktop Gmail client. Follow the product and architecture documents in this repository. Do not silently redefine product scope.

## 2. Read before coding

Before making changes, read:
- `README.md`
- `PRODUCT.md`
- `UI_UX_SPEC.md`
- `ARCHITECTURE.md`
- `SECURITY.md`
- `ROADMAP.md`
- `OPEN_QUESTIONS.md`

Then inspect the actual repository:
- package manager and workspace structure;
- existing Tauri/Rust setup;
- React/TypeScript conventions;
- lint, format, test, and build scripts;
- current dependencies and versions.

Do not assume the repository is empty or replace working infrastructure without a reason.

## 3. Work protocol

At the beginning of a task:
1. State which milestone and acceptance criteria are in scope.
2. Inspect relevant existing files.
3. Propose a concise implementation plan.
4. Identify unresolved decisions or risks before coding.

During implementation:
- Work only on the requested milestone/task.
- Prefer small, reviewable changes.
- Keep UI, domain logic, API integration, and persistence separated.
- Add tests for behavior, not only snapshots.
- Update documentation when behavior or architecture changes.
- Do not introduce unrelated dependencies.

At completion:
- Summarize changed files and behavior.
- Report commands/tests run and their results.
- List remaining limitations and follow-up tasks.
- Do not claim tests passed if they were not run.

## 4. Coding principles

- TypeScript strictness should remain enabled.
- Use explicit types for command payloads and API/domain models.
- Avoid `undefined` as an intentional domain value; model optional values explicitly and consistently.
- Prefer clear, small modules and functions.
- Do not use `any` without a documented reason.
- Handle errors explicitly; do not swallow errors.
- Never log email content, tokens, OAuth codes, or attachment bytes.
- Keep secrets in the Rust/native secure-storage layer.
- Keep Gmail API calls out of React components.
- Do not let UI components own sync loops.
- Do not use mock data as if it were production data.

## 5. Architecture boundaries

- React communicates with Rust through narrow typed Tauri commands/events.
- Rust owns OAuth, Gmail API access, secure token storage, synchronization, notifications, and database access.
- SQLite is accessed through repositories/migrations, not ad hoc SQL scattered across UI features.
- Each account-scoped record and operation must include a stable account identifier.
- A failure for one account must not stop other accounts.
- Treat message HTML, links, filenames, and attachments as untrusted.

## 6. Security rules

- Never store OAuth tokens in localStorage, frontend state persistence, or plaintext SQLite fields.
- Never embed a confidential OAuth client secret in the frontend or desktop binary.
- Use least-privilege scopes.
- Do not render email HTML in a privileged context.
- Do not enable remote images by default unless product requirements are explicitly changed.
- Keep Tauri capabilities minimal.
- Redact sensitive values from logs and diagnostics.
- Do not claim the local cache is encrypted until encryption and key management are implemented and tested.

## 7. UI rules

- Follow `UI_UX_SPEC.md` and the Figma source.
- Preserve Light, Dark, and System theme behavior.
- Implement loading, empty, error, offline, and success states.
- Keep the active Gmail account visible when relevant.
- Never hide which account will send a message.
- Do not redesign the app without explicit approval.
- Do not invent exact design tokens if source assets are unavailable; document assumptions.

## 8. Testing rules

- Add unit tests for business rules and state transitions.
- Add integration tests for database repositories and migrations.
- Mock Gmail API responses in automated tests.
- Test multi-account isolation.
- Test notification deduplication and routing.
- Test packaged Windows behavior for tray, toast, startup, and close-to-tray.
- Run formatting, linting, type checking, tests, and build where available.

## 9. Scope control

Do not add:
- non-Gmail providers;
- custom backend/relay service;
- calendar, chat, tasks, or AI assistant;
- unrelated analytics or telemetry;
unless the user explicitly approves a scope change.

Do not implement Gmail push via Pub/Sub in the initial no-backend MVP.

## 10. Decision handling

If a requirement is ambiguous:
- Check the docs and Figma source first.
- If still unclear, record it in `OPEN_QUESTIONS.md`.
- Ask the user only when the decision blocks safe or correct implementation.
- Do not silently choose a security-sensitive behavior.
