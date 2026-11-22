---
name: pc-performance-diagnosis
description: Attribute CPU, RAM, disk or GPU usage to the right process and verify one focused improvement.
---
# PC performance diagnosis

1. Establish a baseline at idle and during a reproducible task. Record the process tree and whether measurements refer to private memory, working set or total system use.

2. Separate the UI process from helpers, browser webviews and local model runtimes. A process-group total cannot identify which component is responsible by itself.

3. Look for persistent growth, frequent polling, retained assets, repeated captures or busy animation loops. Change one supported cause rather than applying arbitrary priority settings or aggressive memory trimming.

4. Repeat the same workload and compare like-for-like measurements, including responsiveness. Report the measured gain and tradeoff; do not promise a fixed memory ceiling without verifying the complete active process set.
