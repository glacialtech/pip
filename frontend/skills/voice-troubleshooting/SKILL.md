---
name: voice-troubleshooting
description: Diagnose TTS voice selection and playback without silently falling back to an unwanted system voice.
---
# Voice troubleshooting

1. Identify the selected TTS engine, endpoint, model, voice ID and playback path. Separate the companion's voice from operating-system speech or browser speech synthesis.

2. Query supported voices only through an available service capability. A display label or saved preference is not proof the requested voice reached the synthesis request.

3. Generate a short test utterance and inspect the response type, nonempty audio and playback result. Trace any fallback explicitly; do not disguise a failed neural voice with Microsoft or browser speech.

4. Correct the configuration or routing supported by the evidence and verify the intended voice selection. State whether the sound was actually auditioned or only the request and audio response were checked.
