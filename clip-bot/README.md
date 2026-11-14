# clip-bot

Maak van **publieke audio of video** een clip met **ondertitels**: video (mp4) of
audio (m4a), met ondertiteling in de gesproken taal — of in een gekozen taal
(bv. Nederlands).

Eerste versie (v0.2) van de skill; de basis staat, uitbreidingen volgen.

## Wat het doet

1. Haalt de bron op (Rumble, of elke site die `yt-dlp` kent).
2. Downloadt alleen het stuk dat je nodig hebt (geen volledige aflevering).
3. Schrijft de audio uit en transcibeert met **whisper.cpp** (grote model, woordtijden).
4. Bouwt leesbare ondertitels (max. 2 regels, breekpunten op interpunctie).
5. Snijdt de clip en muxet de ondertitels als **zachte ondertitelspoor** in de mp4
   (of brandt ze in beeld met `--burn`).
6. Schrijft naast de clip altijd een `.srt` en een `.json`-manifest.

## Gebruik

```bash
cd ~/Projecten/MyVideo/clip-bot

# bron controleren (titel, duur, resoluties)
python3 scripts/clipbot.py probe "<url>"

# video-clip 5:00 – 35:00, ondertitels in de gesproken taal
python3 scripts/clipbot.py clip "<url>" -s 5:00 -e 35:00

# audio-clip met Nederlandse ondertitels, ingebrand
python3 scripts/clipbot.py clip "<url>" -s 12:00 -e 18:00 --mode audio --subs nl --burn

# ondertitels bij een bestaand bestand
python3 scripts/clipbot.py subs film.mp4 --lang nl
```

### Opties

| optie | betekenis |
|---|---|
| `-s`, `-e` | start en einde in de bron (`5:00`, `1:02:03`) |
| `--mode video\|audio` | mp4 met beeld, of m4a met alleen geluid |
| `--subs auto\|nl\|en\|…` | taal van de ondertitels; `auto` = gesproken taal |
| `--lang` | taal van het audiospoor (`auto` = automatische detectie) |
| `--burn` | ondertitels in beeld branden i.p.v. zacht inspoelen |
| `--snap SEC` | einde op een afgeronde zin leggen binnen N seconden (standaard 15, `0` = uit) |
| `--height` | maximale videohoogte (standaard 720) |
| `--model` | whisper-model (standaard `large-v3-turbo`) |
| `--fast` | snijden zonder hercoderen (sneller, snijpunt op keyframe) |
| `--force` | transcriptie opnieuw doen i.p.v. cache hergebruiken |

## Uitvoer

`output/<titel>_<start>-<einde>.mp4` + `.srt` + `.json`

Bij een andere ondertiteltaal dan de gesproken taal: `<naam>.<taal>.srt` ernaast,
en de brontaal-versie blijft als `<naam>.srt` bewaard.

## Eisen aan de omgeving

Alleen wat al aanwezig is: `python3`, `curl`, `ffmpeg`, `whisper-cli`, `yt-dlp`.
Er wordt niets geïnstalleerd. Whisper-modellen staan in `~/.cache/whisper-cpp/`.

## Aandachtspunten

- **Bron met ingebakken ondertitels** (zoals DTV): de clip krijgt onze ondertitels
  *bovenop* de bestaande tekst in beeld. Wil je dat niet, gebruik dan
  `--subs` in een andere taal, of vraag om een uitsnede/positie-aanpassing.
- **Rumble** blokkeert gewone scrapers (Cloudflare). Opgelost met een cookie-jar,
  een `Referer`-header en een eigen TS-downloader met retries.
- **Spreker-labels** (wie zegt wat) zitten er nog niet in; transcriptie is
  één stroom tekst.

## Bestanden

```
scripts/clipbot.py      de tool (alleen standaardbibliotheek)
work/                   tijdelijke downloads en tussenstappen (gitignored)
output/                 klare clips (gitignored)
docs/sessies/           sessielogs
STATUS.md               actuele stand en open punten
```
