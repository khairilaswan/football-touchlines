# Match audio

Live matches and saved match playback share the Web Audio mixer. The match supplies the venue, attendance, conditions, player and ball tracking, decisions and the current listener. The audio code only reads match data.

## Listening checks

In **Match Engine Sound Studio**, start with the default mix. Keep playback volume fixed between comparisons.

1. Use **Compare match sound** with the same seat, weather, roof and teams. Compare 400 and 20,000 fans at 80% occupancy. Listen for gaps between local voices, wider organised support in the larger ground and a different response when the visitors score. An empty ground keeps the players and weather.
2. Select rain, grass and a worn pitch. Compare open and fully covered stands from the home end. Listen for rain on the roof, softer bounces in play and wet contact sounds. Wind exposes open stands. Snow adds crunch to foot contacts.
3. Repeat the same sequence at the manager, reverse broadcast and away end positions. Check that pitch sounds and supporter sections move with the listening position. At half-time the players switch ends and the dugouts stay put.
4. Use **Listening tests** to identify attendance, strike type and supporter section without seeing the answer. The tests keep a session score. Use the built-in kick sounds when comparing touches, passes and drives. Uploaded clips replace an entire occasion.
5. **Run load test** overlaps both sections with a goal, penalties, a shot, a net impact and the final whistle. Watch the meter during playback. The mixer may drop lower-priority layers under deliberate overload. Stop the test and check that playback ends.
6. In a match, check bookings, advantage, corners, a sprint from the player camera and a close save. Check that dialogue lowers the match and suppresses shouts. Rewinding should cancel scheduled calls, whistles and delayed crowd replies.

## Controls and limits

- **Weather & ground sounds** controls environmental loops, surface details, flags, boards and turnstiles. The base ball contact stays on the pitch channel. Board hits are inferred from low, fast outward ball crossings outside the goal mouth.
- **Players, officials, bench & PA** controls the English calls, breathing and optional uploaded welcome. A welcome plays for up to eight seconds at opening kick-off with spectators. The sound pack includes it on export. Speech is local to the game and requires no network service.
- **Broadcast compression** controls dynamics before master volume. The stereo output has a soft ceiling. The meter samples recent stereo output in dBFS and shows compressor gain reduction in dB. Short peaks may fall between readings.
- Each mixer allows 64 active or scheduled sources. Crowd and environment layers stop at 44, leaving eight for pitch action and calls and twelve for a three-blast whistle. Dropped counts include rejected layers. The meter reports the shared decoded clip cache, capped at 100 MiB. Playing buffers, reverb, decoder and browser overhead can use additional memory.
- Both new audio banks ship as Ogg Vorbis and MP3. See [recording credits](../public/audio/match/ATTRIBUTION.md) for sources and processing.
