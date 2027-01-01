# Trying the plugin in a music program

The tests load the plugin in a small host of their own and in [clap-validator](https://github.com/free-audio/clap-validator). They cannot say how it feels in a real music program. This list takes about 15 minutes in each one. It needs a program that loads CLAP plugins, such as REAPER or Bitwig Studio.

Turn the volume down first.

1. **Install.** `cargo run --example bundle -- --install`, start the program and let it scan for plugins. "Rhythm Sequencer" appears, by "Frequencies of Life".
2. **Hear it.** Put it on an empty track, set "Built-in sound" to "Pluck", press play. You hear a slow, even row of notes: 146 a minute, an octave slower, tied to the tempo. "Lane 1: Plays" says so.
3. **Send notes.** Set "Built-in sound" to "Off" and put an instrument of the program behind it on the same track. In REAPER that is the next effect in the chain. In Bitwig, put the plugin before the instrument, or let another track take its notes from this one. You hear the instrument.
4. **Presets.** Look for them in the program's own browser. REAPER loads the presets inside CLAP plugins from version 7.68 on, by its own [list of changes](https://www.reaper.fm/whatsnew.txt). If your program shows none, that is worth a note: it may not support CLAP's preset discovery.
5. **Stop.** Set "Lane 1: Note length in steps" to 400 % and stop in the middle. Nothing goes on sounding. The same with bypass, with a click somewhere else in the song, and when you remove the plugin while the song plays.
6. **Loop.** Loop two bars and record what comes out, twice. Both takes have the same notes.
7. **Tempo.** Draw a tempo change from 90 to 150. A locked lane follows; a free one keeps its own speed.
8. **Automation.** Draw a line for "Lane 1: Chance" and one for "Lane 1: Rhythm". The names in the list are readable and the change comes where you drew it.
9. **Save.** Change a few things, save the project, close the program, open it again. Everything is as you left it.
10. **Export.** Render the song to a file and compare it with what you heard.

Write down the program and its version, the system, and what was odd. A [bug report](https://github.com/chethandvg/rhythm-sequencer-clap/issues/new/choose) with these is the most useful thing you can give this project.
