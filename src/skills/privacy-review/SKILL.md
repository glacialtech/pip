---
name: privacy-review
description: Review a requested data flow for unnecessary collection, retention and disclosure.
---
# Privacy review

1. Map the data's source, destination, purpose, storage and retention from actual code or configuration. Distinguish local processing from requests sent to another service.

2. Identify secrets, personal content and unnecessary fields. Check logs, screenshots, exports and error reports as well as the primary request payload.

3. Recommend the narrowest changes that reduce unnecessary collection or retention while preserving the requested function. Avoid assuming that a feature must be removed simply because it handles personal data.

4. Verify the changed flow using redacted fixtures or inspected requests. This is a technical review, not a claim of legal compliance; state which systems and paths were actually examined.
