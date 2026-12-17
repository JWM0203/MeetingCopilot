"""Offline tests for the Python WS audio buffer. Requires NumPy, no weights."""
import json
import sys
import unittest
from pathlib import Path
from unittest.mock import AsyncMock, patch

import numpy as np

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[3] / "tools"), *sys.path]):
    import funasr_stream_server as server


def pcm(samples, value=1638):
    return np.full(samples, value, dtype="<i2").tobytes()


class LocalEndOfStreamTest(unittest.IsolatedAsyncioTestCase):
    async def test_short_speech_produces_final_in_each_model(self):
        for mode, infer in [("stream", "_infer_stream"), ("oneshot", "_infer_oneshot")]:
            with self.subTest(mode=mode), patch.object(server, infer, return_value="测试") as decoder:
                ws = AsyncMock()
                session = server.Session(ws)
                session.mode = mode
                await session.feed(pcm(6400))
                ws.send.assert_not_called()
                await session.flush_sentence()
                self.assertEqual(len(decoder.call_args.args[0]), 6400)
                self.assertEqual(len(session.buf), 0)
                ws.send.assert_awaited_once()
                result = json.loads(ws.send.await_args.args[0])["payload"]["output"]["sentence"]
                self.assertTrue(result["sentence_end"])
                self.assertEqual(result["text"], "测试")
                self.assertEqual(result["end_time"], 400)

    async def test_silent_tail_is_not_speech(self):
        with patch.object(server, "_infer_stream", return_value="spurious"):
            session = server.Session(AsyncMock())
            session.mode = "stream"
            await session.feed(pcm(6400, 0))
            await session.flush_sentence()
            session.ws.send.assert_not_called()

    async def test_sentence_boundary_preserves_next_packet_and_clock(self):
        with patch.object(server, "_infer_stream", side_effect=["一", "", "", "", "二"]):
            session = server.Session(AsyncMock())
            session.mode = "stream"
            block = server.CHUNK_SAMPLES
            await session.feed(pcm(block) + pcm(block * 2, 0) + pcm(6400))
            self.assertEqual(session.samples_seen, block * 3)
            self.assertEqual(len(session.buf), 6400)
            await session.flush_sentence()
            events = [
                json.loads(c.args[0])["payload"]["output"]["sentence"]
                for c in session.ws.send.await_args_list
            ]
            finals = [event for event in events if event["sentence_end"]]
            self.assertEqual([event["text"] for event in finals], ["一", "二"])
            self.assertEqual(finals[1]["begin_time"], 1800)
            self.assertEqual(finals[1]["end_time"], 2200)


if __name__ == "__main__":
    unittest.main()
