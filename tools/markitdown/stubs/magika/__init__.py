"""Size stub for the sidecar: MarkItDown asks Magika (an ONNX model, ~50 MB with onnxruntime) to
sniff file types. Sidekix always passes a real file path, so the extension is enough; this stub
answers "no guess" and MarkItDown falls back to the extension."""


class _Result:
    status = "error"
    prediction = None


class Magika:
    def __init__(self, *args, **kwargs):
        pass

    def identify_stream(self, stream):
        return _Result()

    def identify_bytes(self, data):
        return _Result()

    def identify_path(self, path):
        return _Result()
