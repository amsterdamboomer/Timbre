# Verbeteringen-app — voorstel voor de volgende ronde (pi, 31-12-2026)

Status: VOORSTEL (pi), oncommit klaargezet voor ZCode-review/integratie.
Context: A/B-runs 1–5 op master-kort-vanaf-0503.mp4 (Dialogue-zoom); sidecar heeft
speaker_sync v2 (woord-timing, chunking, flap-fix, woordherstel) — bewezen in run 3.
De naamlijst-aanpak (name_correction + names.txt) is AFGEKEURD en teruggedraaid:
geen bij te houden patch-bestanden; de app moet het structureel doen. De geleerde
mechanismen (soundex-fonetiek, casing-canonicalisatie, punctie-bewaring) staan
beschreven in het sessielog voor hergebruik.

## 1. Truecasing/NER-pass (standaard, deterministisch) — aanbevolen
Offline NER (bijv. spaCy) of lichtere heuristiek + zinseinde-detectie: entiteiten
krijgen correcte casing (buenos aires → Buenos Aires, michael → Michael, zinseinden).
Geen kennisbron nodig; geen handmatige beheer. Dit is de structurele versie van wat
run 3/5 miste aan casing.

## 2. Naamlijst als OPTIONELE app-feature (niet als patch-bestand)
Voor gebruikers die zeldzame eigennamen gegarandeerd goed willen: een naam-instelling
in de app (UI), gevoed per project; sidecar krijgt de namen via het protocol.
Root-cause-les uit de A/B (31-12): gen.rs stuurt alleen de tmp-audio-extract
(`<temp>/myvideo-gen/<job>.wav`) — de sidecar kent de bronvideo niet, dus
"names.txt naast de video" kan niet werken. Protocol v2: `media_path` (of
`names: [...]`) in de job meesturen. Zonder ingestelde namen: geen gedragswijziging.

## 3. LLM-herstel-pass (optionele fase, structuur-discussie)
Spelling van zeldzame eigennamen (Gassel → Gesell) is zonder kennisbron niet op te
lossen. Optionele fase: transcriptie langs een lokaal instructiemodel (Ollama op de
M5) met wereldkennis. Niet-deterministisch — daarom opt-in, nooit standaard.
Filosofie-keuze (ASR-puriteit vs. kennis-nabewerking): aan Patrick.

## 4. min/max_speakers in de Generate-dialoog
Protocol ondersteunt ze al (protocol.rs), de app stuurt None/None. Twee velden
voorkomen pyannote's 15-sprekers-gok op bekende vergadergroottes. Klein, hoog rendement.

## 5. Cue-fontgrootte als instelling (Patricks verzoek, 31-12)
Tekst in cues iets groter — als INSTELLING, toepassen op: overlay (ui.rs),
burn/render textstrip (ab_glyph point size) en ASS-export default style.
Standaard iets groter dan huidig; instelbaar per gebruiker.

## 6. Zoom-specifiek (grote sprong, latere ronde)
Vision-based actieve-spreker-tijdlijn uit Zoom-tegellabels + groene actieve-spreker-
indicator (VideoFlow-methode), als kalibratie/validatie-bron voor pyannote-labels.
Voor Zoom-materiaal de grootste nauwkeurigheidswinst; losse pipeline-component.

## Bewijsmateriaal
- Run 3 (zoom 3): sync v2 bewezen (16.713/16.713 woorden, "2007" terug, 82 cues
  stoppen eerder dan ref); run 4/5: deterministische repeats (diff = 1 timing-regel).
- Fragment-experimenten 31-12: tmp-extract-flow als root cause van de
  naamlijst-blindheid; soundex + casing-mechanismen werkend bewezen (t2–t7 logs).
- Interactieve tussenoplossing (tot de structurele rondes): pi-skill
  `timbre-srt-correctie` (scan → bevestigen → toepassen, met .bak).
