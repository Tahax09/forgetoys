# Feature parity backlog

These utility entries feed the full feature-level implementation and platform verification matrix in [Stage 6.1](../ROADMAP.md#stage-61--feature-parity-and-completion). Every permanent exclusion needs an explicit owner decision.

## Quick Accent

| Feature | Stage 4.5 disposition | Stage 6.1 follow-up |
| --- | --- | --- |
| Hold base letter and use Space or arrows to activate, then release to confirm | Native foreground picker and explicit confirmation. Optional configured macOS chord. | Check whether public APIs can match the trigger and commit semantics without observing ordinary typing or disrupting secure input, native accent menus or IMEs. Review platform-native alternatives. |
| Type the selected glyph in another app | Explicit clipboard copy and user-controlled paste. No qualified cross-app text commit route. | Review public, consented native text insertion or an opt-in platform IME. Require safe focus and secure-field boundaries before enabling it. |
| Language coverage and selection | Ten built-in language groups and their union, one group selected at a time. | Compare all pinned sets. Add justified languages, multiple group selection, custom groups and extended symbols, including multi-scalar variants where verified. |
| Display position, sizing and initial selection | System-styled chooser with base, case and first choice selected by default. | Evaluate overlay placement, size, scaling and initial selection options. Include multiple-display and assistive-technology coverage. |
| Timing, app exclusions and game mode | Explicit activation and bounded chooser lifetime. | Assess which controls remain useful with safe activation. Separately track timing and app or session exclusions if a native trigger becomes viable. |
| Usage ordering and Unicode descriptions | Stable order, no usage recording. Accessible native control names. | Evaluate Unicode names and a privacy-preserving ordering option. Any change to persisted usage requires privacy review. |
| Linux global activation | X11 and Wayland open from a focused ForgeToys window. | Reassess compositor-confirmed activation and secure-input constraints. Verify X11, GNOME, KDE and wlroots separately. |
