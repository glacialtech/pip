"""Encode the smoke-test WAV like a browser's MediaRecorder (WebM/Opus)."""
import sys
import av

with av.open(sys.argv[1]) as source, av.open(sys.argv[2], "w", format="webm") as target:
    stream = target.add_stream("libopus", rate=48000)
    stream.layout = "mono"
    stream.bit_rate = 32000
    resampler = av.AudioResampler(format="fltp", layout="mono", rate=48000)
    for frame in source.decode(audio=0):
        for converted in resampler.resample(frame):
            for packet in stream.encode(converted):
                target.mux(packet)
    for converted in resampler.resample(None):
        for packet in stream.encode(converted):
            target.mux(packet)
    for packet in stream.encode(None):
        target.mux(packet)
