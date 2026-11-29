---
name: whisper-troubleshooting
description: Diagnose speech transcription errors across audio capture, endpoint routing and model availability.
---
# Whisper troubleshooting

1. Capture the exact error, STT mode, configured base URL, route and selected model. Separate microphone capture failure from an HTTP response or a transcription-model error.

2. Check the server's actual advertised routes and readiness before changing model names. A transcription 404 usually identifies a routing or server mismatch to investigate, not proof that a new model must be downloaded.

3. Verify the recorded audio format and duration with a short test sample when available. Distinguish an empty recording from a server that accepted audio but produced no words.

4. Change the smallest supported configuration and run one end-to-end transcription test. Preserve the user's chosen engine and report separately whether capture, request routing and recognition were verified.
