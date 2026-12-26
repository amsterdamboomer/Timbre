"""Unit tests for hallucination_filter — fixtures are the REAL garbled cues
from the Dialogue 2.0 item (16-12-2026, published at 12:40–12:44) plus
genuine-speech lookalikes that must survive the filter.

Run:  cd sidecar && .venv/bin/python -m unittest test_hallucination_filter -v
"""

import unittest

import hallucination_filter as hf
import transcribe


def _word(w, start, end, spk):
    return {"word": w, "start": start, "end": end, "speaker": spk}


class SpeakerSplitTests(unittest.TestCase):
    """split_by_speaker_words — an interjection inside a long ASR segment
    must become its own cue (own speaker, own color)."""

    def seg(self, words, text="original segment text"):
        return {"start": words[0]["start"], "end": words[-1]["end"],
                "text": text, "words": words}

    def test_interjection_gets_own_cue(self):
        A, B = "SPEAKER_00", "SPEAKER_01"
        words = [
            _word("So,", 10.0, 10.3, A), _word("the", 10.4, 10.6, A),
            _word("purpose", 10.7, 11.2, A), _word("today", 11.3, 11.8, A),
            _word("We", 12.0, 12.2, B), _word("have", 12.3, 12.6, B),
            _word("Patrick.", 12.7, 13.1, B),
            _word("Oh,", 13.5, 13.7, A), _word("Patrick.", 13.8, 14.1, A),
        ]
        out = transcribe.split_by_speaker_words([self.seg(words)])
        self.assertEqual(len(out), 3)
        self.assertEqual([s["speaker"] for s in out], [A, B, A])
        self.assertEqual(out[1]["text"], "We have Patrick.")
        self.assertAlmostEqual(out[1]["start"], 12.0)
        self.assertAlmostEqual(out[1]["end"], 13.1)
        # Timing never overlaps the neighbours.
        self.assertLessEqual(out[0]["end"], out[1]["start"])
        self.assertLessEqual(out[1]["end"], out[2]["start"])

    def test_undersized_run_folds_into_previous(self):
        A, B = "SPEAKER_00", "SPEAKER_01"
        words = [
            _word("Welcome", 1.0, 1.6, A), _word("everyone.", 1.7, 2.2, A),
            _word("eh", 5.0, 5.1, B),
            _word("So", 5.2, 5.5, A), _word("the", 5.6, 5.8, A),
        ]
        out = transcribe.split_by_speaker_words([self.seg(words)])
        self.assertEqual(len(out), 2)
        self.assertEqual([s["speaker"] for s in out], [A, A])
        self.assertEqual(out[0]["text"], "Welcome everyone. eh")
        self.assertAlmostEqual(out[0]["end"], 5.1)

    def test_single_speaker_segment_untouched(self):
        A = "SPEAKER_00"
        words = [_word("Hello", 0.0, 0.5, A), _word("there.", 0.6, 1.0, A)]
        seg = self.seg(words)
        out = transcribe.split_by_speaker_words([seg])
        self.assertEqual(len(out), 1)
        self.assertIs(out[0], seg)  # original object, text untouched

    def test_no_words_passthrough(self):
        seg = {"start": 0.0, "end": 1.0, "text": "plain"}
        out = transcribe.split_by_speaker_words([seg])
        self.assertEqual(len(out), 1)
        self.assertIs(out[0], seg)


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
