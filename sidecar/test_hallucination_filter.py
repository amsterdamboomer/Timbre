"""Unit tests for hallucination_filter — fixtures are the REAL garbled cues
from the Dialogue 2.0 item (16-12-2026, published at 12:40–12:44) plus
genuine-speech lookalikes that must survive the filter.

Run:  cd sidecar && .venv/bin/python -m unittest test_hallucination_filter -v
"""

import unittest

import hallucination_filter as hf


class ForeignScriptTests(unittest.TestCase):
    # Cue 127 of the published VTT: one CJK char inside English text.
    CJK = ("uh it was a weekly meeting and she said that the erằngaando "
           "prophet and the基z")

    # Cue 131: Cyrillic + Polish inside English text.
    CYRILLIC = ("Тогда rumpelstil, działos Rasmussen and Michal Haas, "
                "Nomas Cardinелas saying that")

    def test_cjk_garble_flagged(self):
        self.assertEqual(hf.classify(self.CJK), hf.FOREIGN_SCRIPT)

    def test_cyrillic_garble_flagged(self):
        self.assertEqual(hf.classify(self.CYRILLIC), hf.FOREIGN_SCRIPT)

    def test_clean_english_passes(self):
        self.assertIsNone(hf.classify(
            "So now I'm going to jump back in time to, as I mentioned."))

    def test_dutch_passes(self):
        self.assertIsNone(hf.classify(
            "Dit is een gewone Nederlandse zin met wat vreemde woorden."))

    def test_non_latin_language_not_flagged(self):
        self.assertIsNone(hf.classify(self.CYRILLIC, latin_language=False))

    def test_empty_passes(self):
        self.assertIsNone(hf.classify(""))
        self.assertIsNone(hf.classify("   "))


class RepetitionLoopTests(unittest.TestCase):
    # Published cue at 51:52: the "and precise" loop.
    PRECISE = ("complex, and precise, and precise, and precise, and precise, "
               "and precise")
    # Published cue at 81:42: the "daughter came and his" loop.
    DAUGHTER = ("daughter came and his daughter came and his daughter came "
                "and his daughter came")
    # Published cue at 12:42: "the of the of the" fragment.
    OF_THE = "the of the of the ramb werder of the gang of five which is part of the team"

    def test_precise_loop_flagged(self):
        self.assertEqual(hf.classify(self.PRECISE), hf.REPETITION_LOOP)

    def test_daughter_loop_flagged(self):
        self.assertEqual(hf.classify(self.DAUGHTER), hf.REPETITION_LOOP)

    def test_of_the_loop_not_text_only(self):
        # Word salad without a *consecutive* loop: text-only checks must not
        # flag it — it is caught by the decode-fallback signal instead
        # (high temperature + low confidence), tested below.
        self.assertIsNone(hf.classify(self.OF_THE))

    def test_of_the_loop_caught_by_decode_fallback(self):
        self.assertEqual(
            hf.classify(self.OF_THE, avg_logprob=-1.2, temperature=0.6),
            hf.DECODE_FALLBACK)

    def test_rhetorical_repetition_passes(self):
        # Real speech: "…creating fear, fear of not having enough, fear of
        # losing what…" — repeats with gaps, no consecutive n-gram loop.
        self.assertIsNone(hf.classify(
            "in terms of creating fear fear of not having enough fear of "
            "losing what"))

    def test_short_two_word_stumble_passes(self):
        self.assertIsNone(hf.classify("I was I was there that day, back then."))


class MetadataTests(unittest.TestCase):
    def test_no_speech_flagged(self):
        self.assertEqual(
            hf.classify("uh", avg_logprob=-1.5, no_speech_prob=0.9),
            hf.NO_SPEECH)

    def test_low_confidence_alone_passes(self):
        # Accented but real speech: low-ish logprob without fallback temp.
        self.assertIsNone(hf.classify(
            "and we care about a lot of these same issues",
            avg_logprob=-1.1, temperature=0.0))

    def test_blacklist_flagged(self):
        self.assertEqual(hf.classify("Thanks for watching!"), hf.BLACKLIST)
        self.assertEqual(hf.classify("Please subscribe to my channel"),
                         hf.BLACKLIST)

    def test_normal_sentence_with_metadata_passes(self):
        self.assertIsNone(hf.classify(
            "And Mark Lewis was a part of that weekly conversation.",
            avg_logprob=-0.3, no_speech_prob=0.02, compression_ratio=1.4,
            temperature=0.0))


class CollapseTests(unittest.TestCase):
    # The published echo: the weekly-zoom sentence appears twice in a row.
    ECHO_A = ("there was this weekly zoom meeting that was centered around "
              "carlos's organization it was basically uh focused on how do we "
              "support the silvio gassell movement")
    ECHO_B = ("there was this weekly zoom meeting that was centered around "
              "carlos's organization it was basically uh focused on how do we "
              "support um the silvio gassell movement")

    def test_echo_duplicate_collapsed(self):
        prev = {"start": 750.6, "end": 758.1, "text": self.ECHO_A}
        cur = {"start": 758.1, "end": 764.0, "text": self.ECHO_B}
        kept, n = hf.collapse_duplicates([prev, cur])
        self.assertEqual(n, 1)
        self.assertEqual(len(kept), 1)
        self.assertEqual(kept[0]["end"], 764.0)

    def test_genuine_short_repeat_kept(self):
        prev = {"start": 579.0, "end": 579.7, "text": "I would love to."}
        cur = {"start": 579.7, "end": 580.3, "text": "I would love to."}
        kept, n = hf.collapse_duplicates([prev, cur])
        self.assertEqual(n, 0)
        self.assertEqual(len(kept), 2)

    def test_far_apart_duplicates_kept(self):
        text = "and over time it became something broader than that"
        prev = {"start": 100.0, "end": 103.0, "text": text}
        cur = {"start": 200.0, "end": 203.0, "text": text}
        kept, n = hf.collapse_duplicates([prev, cur])
        self.assertEqual(n, 0)
        self.assertEqual(len(kept), 2)

    def test_different_speakers_not_collapsed(self):
        prev = {"start": 10.0, "end": 15.0, "text": self.ECHO_A,
                "speaker": "SPEAKER_00"}
        cur = {"start": 15.0, "end": 21.0, "text": self.ECHO_B,
               "speaker": "SPEAKER_01"}
        kept, n = hf.collapse_duplicates([prev, cur])
        self.assertEqual(n, 0)
        self.assertEqual(len(kept), 2)


if __name__ == "__main__":
    unittest.main()
