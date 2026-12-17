"""Local E5 inference over stdin/stdout. No network, downloads or remote code."""

import json
import sys
from pathlib import Path

import numpy as np
import onnxruntime as ort
from tokenizers import Tokenizer


def main(directory):
    tokenizer = Tokenizer.from_file(str(directory / "tokenizer.json"))
    tokenizer.enable_truncation(max_length=512)
    tokenizer.enable_padding(pad_id=1, pad_token="<pad>")
    options = ort.SessionOptions()
    options.intra_op_num_threads = 2
    options.inter_op_num_threads = 1
    session = ort.InferenceSession(
        str(directory / "onnx" / "model_quantized.onnx"),
        sess_options=options,
        providers=["CPUExecutionProvider"],
    )
    inputs = {item.name for item in session.get_inputs()}
    for line in sys.stdin:
        batch = tokenizer.encode_batch(json.loads(line))
        ids = np.asarray([item.ids for item in batch], dtype=np.int64)
        mask = np.asarray([item.attention_mask for item in batch], dtype=np.int64)
        feeds = {"input_ids": ids, "attention_mask": mask}
        if "token_type_ids" in inputs:
            feeds["token_type_ids"] = np.zeros_like(ids)
        hidden = session.run(None, feeds)[0]
        weights = mask[..., None].astype(np.float32)
        mean = (hidden * weights).sum(axis=1) / weights.sum(axis=1).clip(min=1)
        vectors = mean / np.linalg.norm(mean, axis=1, keepdims=True).clip(min=1e-12)
        print(json.dumps(vectors.tolist(), allow_nan=False), flush=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
