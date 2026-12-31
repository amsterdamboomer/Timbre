"""Unit tests for speaker_sync — word-timed cue bounds, flap stabilisation,
stray folding and sentence-boundary chunking.

Fixtures mirror the situations from the 2026-12-27 analysis: coarse ASR
segment bounds with silence tails, pyannote label flaps, and long cues
that must keep pace with the speaker.

Run:  cd sidecar && .venv/bin/python -m unittest test_speaker_sync -v
"""

import unittest

import speaker_sync as ss


def _word(w, start, end, spk=None):
    return {"word": w, "start": start, "end": end, "speaker": spk}


def _seg(words, start=None, end=None, **meta):
    return {
        "start": start if start is not None else float(words[0]["start"]),
        "end": end if end is not None else float(words[-1]["end"]),
        "text": "unused",
        "words": words,
        **meta,
    }


class CueBoundsTests(unittest.TestCase):
    """Proposal 1: cue bounds track the words, not the coarse segment."""

    def test_silence_tail_and_late_head_trimmed(self):
        # Segment 10.0–18.0 but the speech is only 11.0–15.0.
        words = [_word("hello", 11.0, 11.4), _word("world", 11.5, 12.0),
                 _word("again", 14.6, 15.0)]
        cues, m = ss.build_cues([_seg(words, start=10.0, end=18.0)])
        self.assertEqual(len(cues), 1)
        self.assertAlmostEqual(cues[0]["start"], 11.0 - ss.PRE_ROLL, places=6)
        self.assertAlmostEqual(cues[0]["end"], 15.0 + ss.POST_ROLL, places=6)
        self.assertEqual(m["head_trims"], 1)
        self.assertEqual(m["tail_trims"], 1)

    def test_start_clamps_at_zero(self):
        words = [_word("go", 0.05, 0.4)]
        cues, _ = ss.build_cues([_seg(words, start=0.0, end=0.4)])
        self.assertGreaterEqual(cues[0]["start"], 0.0)

    def test_no_words_falls_back_to_segment_bounds(self):
        seg = {"start": 5.0, "end": 7.0, "text": "align failed",
               "words": [{"word": "", "start": None, "end": None}]}
        cues, m = ss.build_cues([seg])
        self.assertEqual(cues[0]["start"], 5.0)
        self.assertEqual(cues[0]["end"], 7.0)
        self.assertEqual(m["no_words"], 1)

    def test_metadata_carries_over(self):
        words = [_word("hi", 1.0, 1.3)]
        cues, _ = ss.build_cues(
            [_seg(words, avg_logprob=-0.3, temperature=0.0)])
        self.assertEqual(cues[0]["avg_logprob"], -0.3)
        self.assertEqual(cues[0]["temperature"], 0.0)


class FlapTests(unittest.TestCase):
    """Proposal 2: short mid-segment label flaps fold into the neighbour."""

    def test_short_flip_is_stabilised(self):
        A, B = "SPEAKER_00", "SPEAKER_01"
        words = ([_word("one", 10.0, 10.3, A), _word("two", 10.4, 10.7, A),
                  _word("three", 10.8, 11.1, A),
                  _word("yeah", 11.2, 11.4, B), _word("no", 11.5, 11.7, B),
                  _word("four", 11.8, 12.1, A), _word("five", 12.2, 12.5, A),
                  _word("six", 12.6, 12.9, A)])
        cues, m = ss.build_cues([_seg(words)])
        self.assertEqual(m["flipfix"], 1)
        self.assertEqual(len(cues), 1)  # everything merged into one A cue
        self.assertEqual(cues[0]["speaker"], A)
        self.assertIn("yeah", cues[0]["text"])

    def test_flip_by_duration_only(self):
        # 1 word but 0.8 s long — still a flap (duration rule).
        A, B = "SPEAKER_00", "SPEAKER_01"
        words = ([_word("one", 10.0, 10.2, A), _word("two", 10.3, 10.5, A),
                  _word("uuuuh", 10.6, 11.4, B),
                  _word("three", 11.5, 11.7, A), _word("four", 11.8, 12.0, A)])
        cues, m = ss.build_cues([_seg(words)])
        self.assertEqual(m["flipfix"], 1)
        self.assertEqual(cues[0]["speaker"], A)

    def test_long_interjection_keeps_own_colour(self):
        A, B = "SPEAKER_00", "SPEAKER_01"
        # 4 words / 2.5 s wedged between two A runs: too big to be a flap.
        words = ([_word("so", 10.0, 10.3, A), _word("then", 10.4, 10.8, A),
                  _word("you", 11.0, 11.3, B), _word("forgot", 11.4, 11.8, B),
                  _word("patrick", 11.9, 12.4, B), _word("again", 12.5, 13.0, B),
                  _word("right", 13.2, 13.6, A), _word("yes", 13.7, 14.0, A)])
        cues, m = ss.build_cues([_seg(words)])
        self.assertEqual(m["flipfix"], 0)
        self.assertEqual(len(cues), 3)
        self.assertEqual(cues[1]["speaker"], B)

    def test_edge_run_never_relabelled(self):
        # Short B run at the END of the segment: no "next" run to prove a
        # flap — must survive (legacy fold only takes 1-word < 0.5 s).
        A, B = "SPEAKER_00", "SPEAKER_01"
        words = ([_word("one", 10.0, 10.4, A), _word("two", 10.5, 10.9, A),
                  _word("ok", 11.0, 11.2, B), _word("ok", 11.3, 11.5, B)])
        cues, m = ss.build_cues([_seg(words)])
        self.assertEqual(m["flipfix"], 0)
        self.assertEqual(cues[-1]["speaker"], B)


class StrayFoldTests(unittest.TestCase):
    """Legacy rule, ported verbatim: 1-word < 0.5 s blips fold.

    A mid-segment blip is caught by the flap stabiliser first (both
    neighbours prove the flip); the fold is what handles the *edge* cases
    where only one neighbour exists — that is what these tests prove.
    """

    def test_edge_blip_folds_into_neighbour(self):
        A, B = "SPEAKER_00", "SPEAKER_01"
        # Blip at the END of the segment: no next run → fold into previous.
        words = ([_word("one", 10.0, 10.4, A), _word("two", 10.5, 10.9, A),
                  _word("three", 11.0, 11.4, A), _word("hm", 11.6, 11.75, B)])
        cues, m = ss.build_cues([_seg(words)])
        self.assertEqual(m["folds"], 1)
        self.assertEqual(m["flipfix"], 0)
        self.assertEqual(len(cues), 1)
        self.assertEqual(cues[0]["speaker"], A)

    def test_leading_blip_folds_forward(self):
        A, B = "SPEAKER_00", "SPEAKER_01"
        # Blip at the START of the segment: fold into the next run.
        words = ([_word("hm", 10.0, 10.15, B),
                  _word("one", 10.4, 10.8, A), _word("two", 10.9, 11.3, A)])
        cues, m = ss.build_cues([_seg(words)])
        self.assertEqual(m["folds"], 1)
        self.assertEqual(len(cues), 1)
        self.assertEqual(cues[0]["speaker"], A)


class ChunkTests(unittest.TestCase):
    """Proposal 4: long cues split at sentence boundaries, word-timed."""

    def _long_sentence_run(self):
        A = "SPEAKER_00"
        words = []
        t = 10.0
        # ~8.5 s of speech: sentence ends at 13.0 ("sentence.") and
        # 16.5 ("again."), then a 1.8 s tail. Total dur > MAX_CUE_SEC.
        for text, dur in [("so", 0.3), ("this", 0.3), ("is", 0.2),
                          ("a", 0.2), ("long", 0.4), ("sentence.", 0.5),
                          ("and", 0.3), ("then", 0.3), ("it", 0.2),
                          ("happens", 0.4), ("again.", 0.5),
                          ("tail", 0.4), ("words", 0.4), ("follow", 0.4)]:
            words.append(_word(text, t, t + dur, A))
            t += dur + 0.1
        return words

    def test_long_run_chunks_at_sentence(self):
        words = self._long_sentence_run()
        cues, m = ss.build_cues([_seg(words)])
        self.assertEqual(len(cues), 2)
        self.assertEqual(m["chunks"], 1)
        # Split lands at the sentence end closest to the middle.
        self.assertTrue(cues[0]["text"].endswith("sentence."))
        self.assertTrue(cues[1]["text"].endswith("follow"))
        # Both chunks stay within the max cue duration (roll included).
        for cue in cues:
            self.assertLessEqual(cue["end"] - cue["start"],
                                 ss.MAX_CUE_SEC + ss.PRE_ROLL + ss.POST_ROLL + 0.01)

    def test_no_punctuation_no_forced_split(self):
        A = "SPEAKER_00"
        words = []
        t = 10.0
        for _ in range(30):  # ~9 s, no punctuation at all
            words.append(_word("word", t, t + 0.25, A))
            t += 0.3
        cues, m = ss.build_cues([_seg(words)])
        self.assertEqual(m["chunks"], 0)
        self.assertEqual(len(cues), 1)

    def test_short_side_rejects_split(self):
        # Sentence end at 1.0 s → left side < MIN_CHUNK_SEC → no split,
        # even though the run is long.
        A = "SPEAKER_00"
        words = ([_word("hi.", 10.0, 11.0, A)] +
                 [_word(f"w{i}", 10.1 + i * 0.3, 10.3 + i * 0.3, A)
                  for i in range(20)])
        cues, m = ss.build_cues([_seg(words)])
        self.assertEqual(m["chunks"], 0)
        self.assertEqual(len(cues), 1)

    def test_soft_punctuation_fallback(self):
        A = "SPEAKER_00"
        words = []
        t = 10.0
        for text, dur in [("a", 0.2), ("b,", 0.2), ("c", 0.2), ("d", 0.2),
                          ("e", 0.2), ("f", 0.2)] * 3:
            words.append(_word(text, t, t + dur, A))
            t += dur + 0.35  # stretch to > 6 s total
        cues, m = ss.build_cues([_seg(words)])
        self.assertGreater(m["chunks"], 0)


class RecoveryTests(unittest.TestCase):
    """Align-missers (start/end None, often numbers) stay in the text.

    The A/B run (28-12) lost 53 words this way ("2007,", "1862"); they must
    stay in the cue text attached to their timed neighbour — timing exact,
    text complete.
    """

    def test_untimed_word_kept_in_text(self):
        A = "SPEAKER_00"
        words = [
            _word("And", 10.0, 10.2, A), _word("then", 10.25, 10.4, A),
            {"word": "2007,", "start": None, "end": None, "speaker": A},
            _word("I", 10.5, 10.6, A),
        ]
        cues, m = ss.build_cues([_seg(words, start=10.0, end=10.6)])
        self.assertEqual(len(cues), 1)
        self.assertEqual(cues[0]["text"], "And then 2007, I")
        self.assertAlmostEqual(cues[0]["start"], 10.0 - ss.PRE_ROLL, places=6)
        self.assertAlmostEqual(cues[0]["end"], 10.6 + ss.POST_ROLL, places=6)
        self.assertEqual(m["recovered_words"], 1)

    def test_leading_and_trailing_untimed_kept(self):
        A = "SPEAKER_00"
        words = [
            {"word": "Chapter", "start": None, "end": None, "speaker": A},
            _word("one", 11.0, 11.3, A), _word("begins", 11.4, 11.8, A),
            {"word": "now.", "start": None, "end": None, "speaker": A},
        ]
        cues, _ = ss.build_cues([_seg(words, start=11.0, end=11.8)])
        self.assertEqual(cues[0]["text"], "Chapter one begins now.")

    def test_untimed_survives_chunk_split(self):
        # Long chunked run with an untimed word in the second half: the
        # recovered word must end up in exactly one of the chunks — together
        # the chunk texts contain every word.
        A = "SPEAKER_00"
        words, t = [], 10.0
        for i, text in enumerate(
                ["so", "this", "is", "one", "long", "sentence.",
                 "and", "then", "it", "happens", "again.",
                 "tail", "words", "here"]):
            if i == 7:  # unaligned word inside the second chunk
                words.append({"word": "1862,", "start": None,
                              "end": None, "speaker": A})
            words.append(_word(text, t, t + 0.3, A))
            t += 0.45
        cues, m = ss.build_cues([_seg(words, start=10.0, end=t)])
        self.assertGreater(len(cues), 1)
        joined = " ".join(c["text"] for c in cues)
        self.assertIn("1862,", joined)
        self.assertEqual(m["recovered_words"], 1)


class MultiSpeakerTests(unittest.TestCase):
    """The Dialogue 2.0 case: interjection inside a long ASR segment."""

    def test_interjection_gets_own_word_timed_cue(self):
        A, B = "SPEAKER_00", "SPEAKER_01"
        words = ([_word("so", 10.0, 10.3, A), _word("the", 10.4, 10.6, A),
                  _word("purpose", 10.7, 11.2, A), _word("today", 11.3, 11.8, A),
                  _word("is", 11.9, 12.1, A),
                  _word("you", 12.3, 12.5, B), _word("forgot", 12.6, 13.0, B),
                  _word("patrick", 13.1, 13.6, B),
                  _word("and", 13.8, 14.1, A), _word("then", 14.2, 14.6, A),
                  _word("we", 14.7, 15.0, A), _word("continue", 15.1, 15.6, A)])
        cues, m = ss.build_cues([_seg(words, start=9.9, end=17.0)])
        self.assertEqual(len(cues), 3)
        self.assertEqual([c["speaker"] for c in cues], [A, B, A])
        # The middle cue is word-timed, not segment-timed.
        self.assertAlmostEqual(cues[1]["start"], 12.3 - ss.PRE_ROLL, places=6)
        self.assertAlmostEqual(cues[1]["end"], 13.6 + ss.POST_ROLL, places=6)
        # One segment, one real tail: the LAST cue ends before 17.0. The two
        # cues before it are not tail trims (they are followed by speech).
        self.assertEqual(m["tail_trims"], 1)
        self.assertEqual(m["head_trims"], 0)


class MetricsTests(unittest.TestCase):
    """Head/tail are measured once per segment — on its first and last cue.

    Regression: every cue used to be measured against the segment bounds, so
    each split or chunk counted as a full head+tail trim and trim_sec was
    inflated many times over (the 3-cue fixture reported 15.3 s for 1.24 s).
    """

    def test_trim_sec_counts_head_and_tail_once(self):
        A, B = "SPEAKER_00", "SPEAKER_01"
        words = ([_word("so", 10.0, 10.3, A), _word("the", 10.4, 10.6, A),
                  _word("purpose", 10.7, 11.2, A), _word("is", 11.9, 12.1, A),
                  _word("you", 12.3, 12.5, B), _word("forgot", 12.6, 13.0, B),
                  _word("patrick", 13.1, 13.6, B),
                  _word("and", 13.8, 14.1, A), _word("then", 14.2, 14.6, A),
                  _word("continue", 15.1, 15.6, A)])
        cues, m = ss.build_cues([_seg(words, start=9.9, end=17.0)])
        expected = (cues[0]["start"] - 9.9) + (17.0 - cues[-1]["end"])
        self.assertAlmostEqual(m["trim_sec"], expected, places=6)
        self.assertEqual((m["head_trims"], m["tail_trims"]), (0, 1))

    def test_trim_sec_is_zero_without_head_or_tail(self):
        A = "SPEAKER_00"
        words = [_word("one", 10.0, 10.4, A), _word("two", 10.5, 10.9, A),
                 _word("three", 11.0, 11.4, A)]
        # Segment bounds == word bounds: nothing to trim, even with 3 cues.
        cues, m = ss.build_cues([_seg(words, start=10.0, end=11.4)])
        self.assertEqual(m["trim_sec"], 0.0)
        self.assertEqual((m["head_trims"], m["tail_trims"]), (0, 0))

    def test_trim_sec_sums_over_segments(self):
        A = "SPEAKER_00"
        seg1 = _seg([_word("a", 11.0, 11.5, A), _word("b", 11.6, 12.0, A)],
                    start=10.0, end=12.0)          # 1 s of lead-in silence
        seg2 = _seg([_word("c", 20.0, 20.5, A), _word("d", 20.6, 21.0, A)],
                    start=20.0, end=23.0)          # 2 s of trailing silence
        cues, m = ss.build_cues([seg1, seg2])
        # The cue reaches ss.PRE_ROLL before its first word and ss.POST_ROLL
        # after its last, so the measured trim is the silence minus that roll.
        expected = (1.0 - ss.PRE_ROLL) + (2.0 - ss.POST_ROLL)
        self.assertAlmostEqual(m["trim_sec"], expected, places=6)
        self.assertEqual((m["head_trims"], m["tail_trims"]), (1, 1))


if __name__ == "__main__":
    unittest.main()
