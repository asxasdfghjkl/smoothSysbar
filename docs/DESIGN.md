# How Smooth works

This is the map: what the parts are, which rules hold them together, and the reasons that cannot be read from the code.

## Rules

1. **The taskbar can always be brought back.** Everything that touches it is written so that the program may die on the next line.
2. **Nothing runs when nothing happens.** The program sleeps in `GetMessageW`. There are no frames, no polling for things that can
   announce themselves, and what must be polled (processor load, for example) is polled only while it is on screen.
3. **What moves is moved by the compositor.** The program says where things should end up; Windows' own compositor gets them
   there, on its own thread and at the refresh rate of each screen. A busy program does not make a movement stutter.
4. **What can be decided without Windows is decided in `core`** and has tests.
5. **No guest code in other programs.** No injection, no hooks inside other processes, no changed system files.

## Crates

```
motion   springs; no dependencies            ┐
shapes   colours, palettes, rectangles       ├ MIT or Apache-2.0, usable on their own
compose  glass, text, small moving parts     ┘
core     settings, dates, search, parsers, which button belongs to which window
platform windows, keys, sound, media, network, notifications, taskbar, tray
shell    state, views, input, and the loop that ties them together
```

`compose` knows nothing about the shell, `platform` draws nothing, and `core` has no Windows in it.

## Dragging inside panels

Every drag-and-drop list follows the same pattern: the dragged item leaves an accent-outlined placeholder at the slot where it will land, an unclipped ghost of the item follows the pointer above the panel (held on the page so it does not lag behind a spring), and the other items are sprites that glide to their new positions with the follow spring only while the drag is active. Dropping settles the item into the placeholder. This applies to Start's pinned items, named group cards, group popup items, the Settings → Bar → Islands list and the System tray panel's icons; bar apps and pinned tray icons follow the pointer while their neighbours glide in the same spirit. New draggable lists must reuse this placeholder + ghost + displacement animation pattern rather than only reordering live.

## One screen

Each monitor has a pair of windows covering all of it:

- the **showing** window has no redirection bitmap, holds the tree of visuals and lets every click through;
- the **input** window is invisible and has a region cut to the islands and panels, so clicks elsewhere reach whatever is below.

One pair per screen, however many islands there are, is what makes a pill able to grow into a panel without any window being
resized. With *Floating panels* enabled, the same pair draws the panel separately and leaves the islands in place.
Neither window ever takes part in Alt+Tab, Win+Tab or “show desktop”.

Above the painted content come live window pictures from the window manager (`compose/thumbs.rs`).

## Glass

A `Glass` is a backdrop, a tint, a rim, a shadow and content. All of them are tied by expressions to **five numbers in one property
set**: x, y, width, height, corner radius. The springs run on those numbers. The parts cannot drift apart while the shape
changes, because none of them has a size of its own.

Three backdrops: *live* (blurred windows behind, from the host backdrop brush), *wallpaper* (a blurred picture painted once, the
cheapest that still looks like glass) and *solid* (also used when Windows is told to show no transparency).

The live backdrop shows what is behind the *window*, never the glass below in the same window. So a menu, which opens over panels, has a second
blur between backdrop and tint that takes care of those (`Glass::over`).

## Movement

`motion` describes springs by angular frequency and damping, and keeps an exact model of each one that runs. When a movement is
interrupted, the model supplies the position and the velocity at that moment and the next spring starts from there. This avoids asking
the compositor, whose answer would be a frame old.

Measured, because the documentation says otherwise: what the Windows spring animation calls `Period` is `1/ω`, not the time of one
oscillation.

Three things move on layers of their own, so that they never have to know about each other:

- An island sits in a *carrier* (`compose/play.rs`) that takes it over the edge of the screen and back. All islands set out from the pointer: the delay grows
  with the distance to it, and what is close starts smaller and is damped less, so it swings further. That is why the bar looks fullest where the
  pointer is. A carrier that is called back halfway turns around where it is.
- An app icon is two visuals. The outer one glides along the bar and grows under the pointer, by an expression; the inner one is squashed by a click
  and hops.
- The highlight of a button is squeezed, and a round light clipped to the button spreads from the click. It is thrown away afterwards.

To put a moving value somewhere *at once*, start an animation of a millisecond (`glass::put`). Stopping the old one and setting the value looks right
and is wrong now and then: the compositor skips a value it believes to be there already, and does not know where an animation has left it.
For the same reason a spring from a value to the same value is not started at all.

If Windows is set to show no animations, values jump and only short fades remain.

## Painting

A view is a function `fn(&mut Ui)`. It draws itself and, in the same pass, records what it is made of: clickable spots with their action and
accessible name, and things that must move (progress, wave, caret, running text). The record is then used for hit
testing, keyboard focus, hover frames and screen readers. There is no tree of widgets that could disagree with the picture.

Everything that changes has a topic (a bit). A message sets bits, and a surface repaints if it cares about one of them. Long lists are
painted in strips, only near what is visible.

Direct2D draws into composition surfaces. The device is WARP, Windows' software rasteriser: the pictures are small and
rarely change, and on the computer this was written on the driver of a hardware device alone took the program from 31 to 110 MB. The blur, the springs and the blending are done by
the compositor on the graphics card either way. The device can be lost at any time, so everything on it can be rebuilt.

Icons are taken straight from the files they are in. The usual way, `IShellItemImageFactory`, leaves every icon it has touched in a list of the shell's, at
256×256 and for as long as the process lives, which made 48 MB for some 230 apps.

## The loop

```
wait → window procedures write events into a queue → events and messages from
threads change the state and set topics → repaint what cares → publish names
for screen readers → wait
```

A window procedure only writes down what happened. Nothing re-enters the program halfway through a change, which is what makes one
mutable `App` possible without locks.

Four things learned the hard way:

- wait in `GetMessageW` with a timer, not in `MsgWaitForMultipleObjects`: the compositor sends out changes from inside `GetMessageW`;
- `GetMessageW` handles *sent* messages without returning, so an event written down there is followed by a posted one;
- the dispatcher queue controller must live as long as its thread;
- do not touch the compositor in a tick that changes nothing, because every touch makes it draw a frame.

Slow work (files, network, icons, sound, media) lives on other threads and answers with messages.

## Keys

The low-level keyboard hook has a thread to itself and only runs a small state machine (`platform/keys.rs`, tested key by key). If the hook did
not return within the time Windows allows, it would be removed without notice, so nothing else may happen there. The machine also compares
its idea of the held keys with the real one, since key releases disappear behind the lock screen and administrator prompts. And a release always
goes where its press went: if Windows saw Ctrl go down and not come up, it would stay down for every program.

## Handing on the keyboard

Start needs the keyboard, so its window is the one in front when something is launched from it. Windows lets a program we start take over from there,
but takes that right back at the next key, and the release of Enter is one. A browser that is running already never had it. The new window would then
lie on top without the keyboard. So whoever starts something says so (`App::expect`), and the first window that is new, or that flashes because it may
not come forward, is brought to the front by us. If the keyboard has moved on in the meantime, nothing happens. If no window comes, the keyboard
goes back to where it was before Start.

## What was copied

`core/stash.rs` keeps the list, `shell/clips.rs` does everything with it. Pictures are saved the way they were copied, each in a folder
of its own, so that the file can have a name that says something wherever it is dragged to. The folder is named after the
picture, so the same one is never there twice. There is room for 60 pictures and 150 other things; what is kept for good does not count.

Pasting is a short wait rather than an action. The thing goes on the clipboard, the window from before gets the keyboard back, and Ctrl+V is only
pressed once that window has had it for a moment and *every key is up*. An Enter still held down would repeat in the other window, and in a chat that
sends the message. If the window does not come, or runs as administrator, it stays with copying, and the pill says so.

A picture counts as a screenshot if it comes from a program that takes them, or right after the keys for one. It then flies from
the pointer to its place in the pill. While the editor of the Snipping Tool is in front, each stroke copies the picture again;
only the last version is worth keeping, so it replaces the one before.

Windows runs a drag in a loop of its own until the button is let go. That loop has a thread for itself (`shell/take.rs`), which borrows the state of the
mouse from ours, or the bar would stand still for as long. Only copying is offered, so no program can take the file out of the list.
The picture on the pointer is ours: Windows draws one only over programs that ask for it, and none on the way there. It leans back from the way it
goes, and a screenshot that nobody took flies back into the pill.

## Taskbar

1. `hide` writes the current state of the taskbar to `taskbar.txt`, then sets it to hide itself and hides its windows. While the file
   exists there is something to put back.
2. The guard process waits for the main one to end, for whatever reason, and puts it back. It is started by an intermediate process that ends at once,
   so it does not belong to the process tree of the main one and “End process tree” does not reach it.
   If Explorer is down at that moment, the guard keeps trying for ten minutes.
3. If both die, the next start (or `smooth --restore`) finds the file.
4. If Explorer restarts, it broadcasts `TaskbarCreated`. The new taskbar is hidden again.

Whoever asks Explorer for something waits for its answer. That is what the thread `taskbar` is for: the interface only ever leaves a
request there and goes on, even if Explorer never answers. On the way out it waits two seconds, and leaves the rest to the guard.

The bar reserves its strip as an ordinary app bar, so maximised windows end above it. A bar that hides by itself reserves nothing.
A second copy of the program (`--strip`, gone at once) says where the strip is: Windows hands the rectangle over in shared memory, but only
between two processes, and the first `Shell_TrayWnd` it finds is our own.

## Hiding

What a screen shows of the bar is one of four things (`Side` in `shell/overlay.rs`): all of it, only the pill, only a panel in the middle
of the screen, or nothing. A pure function decides, from whether the bar is unwanted there (a full-screen window, the setting, a window that
reaches it), whether the pointer called it back, whether something of it is open, and whether the pill has something to say.

- The islands are one row in the middle of the screen. A pill that comes out alone takes the middle itself, and slides to its place in the row
  if the rest of the bar follows.
- With nothing to show, the window is hidden too, so the system can hand the screen to a video or a game directly.
- The input window keeps a thread of two pixels along the edge. Touching it lights up the place at once, and 30 ms later the bar comes out
  from there. It leaves once the pointer is 80 units away.
- What is full screen has the edge to itself, without the thread. A video has buttons down there, and in many games the pointer wanders about
  unseen while the mouse turns the view.
- The space between an island and the edge belongs to the island. The pointer that called the bar is right there, so it already points at something,
  and the edge is easy to hit.
- To notice windows that come close, Smooth listens to the end of every move, and to changes of place only from the thread of the window in
  front: listened to globally, they are reported for everything that moves, the pointer included. A look every two seconds catches the rest.

## Moving windows

A preview dragged out of the bar becomes a card of its own (`Overlay::haul`). It follows the pointer without a spring, on every
screen it touches, so between two screens each shows its part. The outline is where the window will go; no outline means that
letting go changes nothing: over the bar, over the place the preview came from, or on the same screen for a maximised window.

`wins::landing` works that out from the window as it is now, and `wins::move_to` does it. An ordinary window keeps its size,
corrected for the scale of the other screen, and its invisible edges do not count. A maximised one has to be restored first:
Windows keeps it on its screen otherwise. Everything is posted, never sent, so a program that hangs cannot take the bar with it.

The live picture is moved, not registered again, or it would blink with every step of the mouse.

## Notification-area icons

Programs send their icons to the window of class `Shell_TrayWnd`. Smooth has one of the same name in front of Explorer's, reads each request, and
passes it on unchanged, so Explorer stays up to date and takes over without a gap when Smooth ends. The layout of those requests is
not documented by Microsoft; the notes of the [ManagedShell](https://github.com/cairoshell/ManagedShell) project (Apache-2.0) were the source.
The parser accepts any bytes without panicking.

## Limits and faces

Plan limits are read, never asked for. `core/usage.rs` turns each source into the same accounts: the files T3 Code refreshes in
`~/.t3/caches` (only the limits; the rest of those files is left alone), the sessions Codex writes down, what Claude Code hands to its status
line, files or addresses in a format of our own, and the OpenCode Go allowance that OpenCode keeps a key for in its database
(`~/.local/share/opencode/opencode.db`, or an older `auth.json`), asked for at `https://opencode.ai/zen/go/v1/usage` when switched on.
The same account from two sources is one account, with the newer numbers. An
account T3 Code has not refreshed for a day longer than the others is a leftover and is not shown. Numbers, bars and rings say what is left, unless the settings ask for what is used.

The agents of T3 Code come from its database, `userdata/statev2.sqlite`. It is opened read-only and only for the length of one query (3 ms on a
database of 1.2 GB), because T3 Code replaces the file when it tidies up, and only after its write-ahead log has changed. The query asks for
titles and states, never for messages. `core/agents.rs` decides what they mean, by the rules T3 Code applies itself. A database this does not
understand is the same as none.

Windows gives other programs the words of a notification but not its picture. That is in the original text, which Windows keeps in
`wpndatabase.db`; it is opened read-only, with the SQLite that comes with Windows, and only when there is a new notification. If that ever stops working, the icon of the app
is shown instead.

Notifications can be hidden by regular expressions under `[alerts]` `filters` (`app`, `title`, `body`, in each screen's alerts). A rule hides a notification when every filled field matches, ignoring case; the app field checks both the name and the app id. Hidden ones are left out of the home list, the pill and the bell count, and changing a rule updates the list at once without replaying old toasts. New rules are checked before they are kept, and an invalid expression matches nothing. Clearing all notifications removes them from Windows as well: `UserNotificationListener.ClearNotifications` does nothing for desktop apps without package identity, so each notification is removed with `RemoveNotification` instead. Windows replaces an older notification when a newer one from the same app has the same `Tag` and `Group`; those two columns are read from `wpndatabase.db`. The replaced versions are kept in memory per app, group and tag (newest first) and can be expanded under the current notification in the home list; each older version opens like the notification itself and is filtered by the same rules, but is not counted in the bell. Untagged notifications each stay on their own. A group's history lives only as long as its notification stays in Windows and is dropped with the notification, when it is dismissed, or with Clear everything.

## Device battery (Battery Hub)

The battery levels of wireless mice, keyboards, headsets and controllers come from Battery Hub, which reads them from their receivers, cables and Bluetooth. Smooth does not open those devices itself.

Battery Hub serves `\\.\pipe\BatteryHub.State` for the current user only: one UTF-8 JSON line in (`{"cmd":"state"}`, optionally with `"refresh":true` to wake its poll threads), one JSON line out with `version`, `generatedAt` and `devices` (`id`, `name`, `level`, `charging`, `online`, `kind`, `source`, `connection`, `approx`, `updatedAt`, `lowBattery`, `config`). `config` is the device's active onboard configuration/profile name, or empty when it exposes none (currently only Rapoo mice report it). The reply is Battery Hub's in-memory snapshot, so it returns at once; the numbers change only when Battery Hub polls its devices again. The contract is written down in Battery Hub's README as well.

`platform/battery_hub.rs` asks over the pipe with overlapped I/O and a 500 ms limit per read and write, so a missing or stuck Battery Hub cannot hold a thread for long. When it is not running the pipe cannot be opened: the island stays dim, the panel says it is not running and offers to open Battery Hub (its path comes from the settings or the `ExePath` value Battery Hub saves in `HKCU\SOFTWARE\BatteryHub`), and old levels are dropped rather than shown as current.

Smooth keeps one `subscribe` connection to Battery Hub's state pipe: Battery Hub sends the current snapshot immediately and pushes another line whenever its state changes, and Smooth reconnects with backoff when Battery Hub is absent or restarts. Opening the battery panel or pressing its refresh button sends a separate one-shot `refresh:true` query to wake Battery Hub's poll threads. On the bar a charging device shows a filled yellow lightning bolt before its level. `core/battery.rs` parses the reply and picks what to show: the bar shows the online device with the lowest level (or all of them, by settings), coloured by that device's own low-battery threshold, and the panel lists every device the settings do not hide, the most urgent first. A device's profile name (`config`) appears after its percentage on the bar when `[battery].show_profile` (default on) is enabled, even when `hide_names` hides the device name, and in the panel row's detail line. With `[battery].compact` on (the Compact two lines switch on the island settings tab), two or more devices on the bar are split evenly over two parallel rows of smaller text; a single shown device keeps its normal size and one-line layout.

Each device can be given a custom display name and icon by its Battery Hub id in `[battery]` (`names` and `icons`): an icon is one of the built-in kinds (`mouse`, `keyboard`, `headset`, `gamepad`) or a picture file chosen from the settings. Names and icons fall back to what Battery Hub reports (and its device kind) when not set. A custom name made only of spaces hides that device's name on the island and in the panel (settings keep showing the Battery Hub name to identify it); an empty name means use the reported name. `hide_names` hides device names on the bar's island while keeping each device's icon, level and, when enabled, profile name.

The same text can say where a click leads. An address that anybody can open is opened; what only the sender understands is not guessed at, and the app
comes forward instead. A message never puts a window away, as a click on the icon does.

## Dynamic lock

The dynamic lock island locks the session when a paired Bluetooth phone goes away. It is a convenience, not a security boundary: Bluetooth proximity can be relayed or spoofed, and unlocking stays with Windows Hello, PIN or password. Windows' own Dynamic Lock should be left off when this is enabled.

`platform/phone.rs` watches the chosen classic Bluetooth device on a worker thread. Cached `ConnectionStatus` alone is not trusted — an idle phone is often disconnected — so when it is not connected the worker sends an uncached SDP query (`GetRfcommServicesWithCacheModeAsync(Uncached)`) and treats success as present. Public Windows APIs expose no classic Bluetooth RSSI, so the island shows presence, not dBm. The worker is only asked to watch while `[lock].enabled` is true, the island is on a bar, or its panel or settings page is open.

`core/lock.rs` is the state machine. Unlocking, enabling, changing the phone or the radio failing to answer disarms it; the phone must be seen at least once before losing it starts a countdown. While armed, a lost phone starts `absent_secs` (default 45 s); reconnecting cancels it, and the session locks only when the configured idle guard (`idle_secs`, default 30 s, 0 turns it off) is also met. A timed pause (15 min, 1 hour or 4 hours on the panel; runtime only) suppresses locking; if the phone is still absent when it ends, the countdown starts again from the end of the pause. Bluetooth being off on this computer never locks.

The island shows the signal (phone icon colour) and lock state: one click opens the panel after the double-click interval, two clicks toggle the master switch, stored in `[lock].enabled` in `smoothSysbar.toml`. The panel has the status card, the switch and the pause buttons; its gear opens Settings → Dynamic lock for choosing the paired phone, the absence delay and the idle guard. `[lock]` is global and is not part of per-screen profiles.

## Uninstalling

Windows has a list of apps and a list of uninstallers, and nothing that ties one to the other. `core/removal.rs` does, by the name without its
version, the program the entry shows as its icon, and the folder. A folder that holds several entries proves nothing, and two entries that fit equally
well are none. Then, and for everything without an entry, the menu leads to *Installed apps* in the settings of Windows.

Packages are removed by Windows directly, games by Steam, and the rest by their own uninstaller. Quite a few of those ask nothing, so Smooth does, and
names what the entry says: “Git”, not the “Git Bash” that was clicked. As uninstallers copy themselves elsewhere and end at once, the end of the
process means nothing. An app counts as gone when its entry is, and only then do its pins go.

## Updating

`shell/update.rs` does it, `core/release.rs` reads what GitHub says. Smooth looks 40 seconds after it starts and every six hours, and tells about each
version once. It never installs anything by itself.

A release counts if it is neither a draft nor a preview, its number is higher, and it has a file `smooth.exe` in this repository with a
SHA-256 sum. The sum is the one GitHub works out for every uploaded file, and nothing is run before it matches. It guards against a broken download, not
against somebody who can publish releases here; that would take a signature.

A running program cannot be overwritten, but it can be renamed. So:

1. The download goes next to the program as `smooth.new.exe`, and has to answer `--version` with `Smooth x.y.z`, the version it was announced as.
   A file for another processor, or one that a virus scanner took away, fails here, while nothing has changed yet.
2. The program is renamed to `smooth.old.exe`, the new one to `smooth.exe`.
3. `smooth.old.exe --handover` waits for the running copy to end, starts the new one and watches it for 20 seconds. If it ends badly or has no
   windows by then, the names are changed back, the old version starts, and says what happened.
4. The new copy deletes `smooth.old.exe` once that is over.

So two things have to stay as they are, because older versions rely on them: the name of the file in a release, and the answer to `--version`.

GitHub answers “not found” for a repository that is not public. In that case Smooth asks `gh`, GitHub's own command line tool, if it is installed;
it signs in by itself, and Smooth never sees a token.

## Profiles

`smoothSysbar.toml` keeps named profiles in `[profiles]`. A profile is a snapshot of every per-screen section — `bar`, `home`, `weather`, `search`, `cpu`, `gpu`, `memory`, `alerts`, `feeds`, `ai` and `battery` — while `general`, `look`, `games` and the shared Start pins/groups/layout stay global. Older profiles missing the newer sections inherit the top-level current settings when parsed. A monitor can be assigned a profile; its `Overlay` then paints and lays out with that profile's sections, while global app behaviour such as notifications and limit warnings follows the main screen's profile, clipboard stays global, and background fetches collect towns, calendars, GitHub users and AI sources from all profiles. Screen assignments use the monitor's device name
(`Monitor::key()`), because `HMONITOR` handles change between runs.

Settings edits the screen its panel was opened on (`Ctx::monitor`, matched against `Display.id`), and the header shows that screen and the name of the profile it uses. Every island/panel settings page reads the screen's effective section and changes go through the matching `*_for_mut` accessor (`bar_for_mut`, `home_for_mut`, `weather_for_mut`, `search_for_mut`, `cpu_for_mut`, `gpu_for_mut`, `memory_for_mut`, `alerts_for_mut`, `feeds_for_mut`, `ai_for_mut`, `battery_for_mut`): they edit the assigned profile when there is one, otherwise the current global settings, and are applied and saved at once. Actions from a screen (pins, hidden apps, icons, tray pins, battery icons and names, calendars, AI sources, weather town) follow the same routing. Each screen arranges its bar's app buttons from its own `bar.pins` and `hidden_apps`. On the first start every bar whose `pins` is still `None` (the current settings and each saved profile) copies the Windows taskbar's pins once and saves them in our config; after that only `bar.pins` is used, even when it is an empty list, so changes to the Windows taskbar no longer affect Smooth. Pinning an app also unhides it on that screen, hiding it takes away an explicit pin, and `hidden_apps` is kept deduplicated. "Apply" assigns a profile to the current screen; "Overwrite" and "Save profile" take everything the current screen uses. Start menu alignment is stored in `bar.start_align`, so each screen's profile can use centered or left alignment independently; older files that kept one value under `[search]` migrate it into the global bar and profiles whose bar has no explicit value. The Windows key opens Start on the screen chosen by `general.start_screen`: the main screen, the active window's screen (falling back to the pointer's screen when there is no active window), or the pointer's screen; the Start panel is kept within the monitor width and clear of the bar. Right-clicking the bar's Start button or pressing Win+X opens a Win+X menu with Windows' system tools and power actions. Alt+Tab follows `general.alt_tab_screen`: `all` lists windows from every screen and shows the switcher on every screen, `active` lists the windows of the active window's screen (falling back to the pointer's screen) and shows the switcher there, and `mouse` uses the pointer's screen for both; typing filters within that list and Del closes a window.

The Start menu's pinned section is shared by every screen: default pinned items live in top-level `start.pins`, named groups in `start.groups` (`name`, `items`), and their mixed order in `start.layout` (item ids and `group:<index>` cards; an empty layout follows the older default-items-then-groups order). Older files kept these under `bar.start_*`; parsing migrates the first non-empty set (from the root bar, then screens' profiles, then any profile) into `[start]`. Each named group is a translucent glass card showing its first four items; clicking the frame opens a scrollable popup with all items, while clicking a preview icon launches it directly. The popup's pencil renames the group in place, and its × moves the items back to Pinned and removes the group; the + button in the Pinned header adds an empty group. Dragging a default item or a group card leaves a translucent placeholder where it will land, keeps the dragged tile under the pointer in an unclipped ghost, and animates the other tiles making room only while the drag is active; the panel and its list keep their size during the drag. Dropping a group card on another pinned tile reorders it among the items; dropping an item on another item reorders it in the default grid, on a group card moves it into that group, and a group frame is outlined when the item goes past the first four. Items in a group popup can be dragged to reorder within the group, and dropping one outside the popup takes it out of the group and puts it back in Pinned. Only pinned items and group cards are draggable; "All apps" stays a fixed list.

The settings sidebar keeps only global categories (General, Profiles, Appearance, Bar, Shortcuts, Privacy, About). Settings that belong to one island are reached from the gear on that island's panel, and on its row under Settings → Bar → Islands: Home (music, stash, to do and notifications of the home panel, plus its minimum list height), Time (timer, focus and calendars of the time panel), Clock and status (weather), Processor (separate On the island / In the panel choices for usage, temperature and power draw, each Off, Number, Chart or Number+chart), Graphics (the same choices for usage, temperature, memory and power, plus the VRAM mode), Memory (choices for percentage, used and total memory, plus top processes in the panel), Disks and Network (choices for free space and activity, and for download and upload, with their own On the island / In the panel pages), Apps (which apps are on the bar, icon size, magnification, labels and hidden apps, plus the Start and search options; Start/search follow this screen's profile while pinned items and groups are shared globally), AI limits, GitHub, Device battery and System tray. The island settings pages that have both island and panel options (Home, Processor, Graphics, Memory, AI limits, Device battery, System tray, Apps) show two tabs, On the island and In the panel (`SettingsTab` in `State.settings_tab`, reset to the island tab when a settings page opens): each tab lists only its own rows, with the current tab part of the settings view key so switching commits any open field and cross-fades the list from its top; on Home only the island display switches belong to the island tab while notifications, T3 Code and panel content live in the panel tab, and pages without both sides (Time, Weather, GitHub) keep a single list. The Islands list follows the bar's actual order and lets islands on the bar be dragged into a new order; islands that are off follow it. Island rows are Body sprites: while dragging, the dragged row leaves an accent-outlined placeholder at its insertion slot and follows the pointer as an unclipped full-row ghost above the page, and the other rows glide to their new positions with the follow spring. Only each row's toggle switch changes whether an island is shown; the rest of the row is a drag handle and does nothing on click. Every island in that list, including Apps, can be switched off; panels whose anchoring island is off open in the middle of the screen, except a floating Start panel, which stays anchored above the Start button on the Apps island even when the Home (pill) island is off on that screen. The pill island is named Home. Clicking the date and time on the Clock and status island opens the Time panel above it: the clock and date, the timer and the calendar, with the calendar shown as a whole month by default. With *Settings → Bar → Floating panels* on (the default), the home and time panels float above their islands, like the other panels, keeping the islands in place; turning it off lets panels grow out of their islands again. The Home island (pill) always begins with a solid bell carrying the number of notifications inside it (`st.notes.len()`, `99+` above that), in every pill state. `home.island_media` (default on, saved with the screen's profile) controls whether the playing media appears on the island; turning it off skips the media states and falls through to the next event, agents or the greeting, while the Home panel's own *Music* switch still controls its media card and preview controls. The home panel opened by the pill is wider: music stays on top and to do and notifications are shown side by side in two columns (each when enabled), with to do's add field under its column; the notification header carries the clear-all button on its right, and `home.min_height` (default 160, typed in px in the settings; values below 80 are raised to 80) keeps the list at least that tall when it is empty. The panel's height is capped by the screen it opens on rather than a fixed 320, and the list only scrolls for real content; Stash is its own tab next to Overview, and dropping something on the pill opens it there. The Processor panel reads usage plus optional package power from Windows performance counters (`Energy Meter\Power` converted from milliwatts); the ACPI `Thermal Zone Information\High Precision Temperature` counter is not used because it only reports a platform thermal zone (often a fixed ~28 °C) rather than the CPU package temperature, so the temperature/power rows and their charts disappear when no real sensor is available or they are switched off in Processor settings. CPU, GPU and memory settings each have independent On the island and In the panel views: cores/rings stay, while optional percentage text, charts and values appear only when the switch for that view is on and the sensor has a reading. GPU settings have separate On the island / In the panel VRAM modes (Used, Total, Used / Total); the last writes one shared unit such as `12/15GB`. The Graphics icon is drawn as a small two-fan card rather than a monitor glyph. The Graphics island (NVML loaded dynamically from `nvml.dll`, absent on machines without an NVIDIA driver) shows the busiest GPU's usage and optional sparkline, temperature, VRAM according to its mode and power; its panel lists every NVIDIA GPU with the panel-side switches applied. The Memory island shows the gauge, percentage and optional chart/used/total; its panel shows the gauge and optional chart, used/total summary and top memory processes. CPU, GPU, Memory, Disk and Network islands each have a compact mode (`compact` in their island views, including the dedicated Disk and Network settings pages): each enabled value is a block of small text and/or a half-width sparkline; the enabled blocks are split evenly over two parallel rows, each flowing left to right (a single value is centred), while the island height stays at 40 px. Every resource value on those islands and panels has a `MeterShow` choice — Off, Number, Chart or Number+chart (`cpu`, `gpu`, `memory`, `disk`, `network` sections; older boolean show/chart switches migrate to the matching choice, and old bar disk/network choices migrate into `disk`/`network`). GPU temperature, VRAM and power histories and per-disk free/busy histories feed the extra sparklines. Calendars accept `https://` and `webcal://` `.ics` addresses; Google Calendar share/embed links (`?cid=` or `?src=`) and bare calendar IDs are converted to the public `.ics` feed, while private Google calendars need their secret `.ics` address.

## Tray icons

`bar.tray_pins` keeps `tray::Icon::key()` values, made of the owner program and the icon's GUID or callback id, so pins
survive restarts. `Island::Tray` paints those icons as sprites on the bar, so the one being dragged follows the pointer and the others glide to their new order; while the island is on and no pins are saved, all
background icons show there. While the System tray island is on, or `bar.quick_tray` is off, Quick settings leaves "In the background" out entirely;
with the island off and `bar.quick_tray` on (default), the status panel lists every background icon there without a pin button. Settings → System tray
switches move icons to and from the bar and toggle "Show icons in quick settings". The System tray panel lists the unpinned icons in a grid; dragging one reorders them (saved in `bar.tray_order`) with a placeholder in its slot, a ghost icon under the pointer and the other icons gliding aside, and its top-right gear opens Settings → System tray. Switching off the System tray island clears its pins.

## Sound

Quick settings puts a button for the current output device at the right end of the volume bar; it opens the Sound panel. A microphone volume bar with its own device button sits under it; that button opens the Microphone panel, which lists the inputs. The Sound panel is two columns: per-app volumes on the left, output devices and spatial sound effects on the right. The audio thread follows both the default render and capture endpoints; microphones come from `EnumAudioEndpoints(eCapture)` and their level through the capture endpoint's `IAudioEndpointVolume`. Spatial formats are read from the endpoint property store (its descriptor values and the chosen format under `{8a845654-d6c3-4cd7-b4eb-243d4bd99032},2`) and switched through `IPolicyConfig::SetPropertyValue`, because the WinRT `SpatialAudioDeviceConfiguration` API reports spatial audio unsupported here.

## Files

In `%LOCALAPPDATA%\SmoothSysbar` (or the folder in `SMOOTHSYSBAR_HOME`):

| | |
|---|---|
| `smoothSysbar.toml` | settings; a wrong value falls back alone, an unreadable file is kept as `smoothSysbar.broken.toml` |
| `todos.json`, `events.json`, `stash.json`, `screen.json` | your data |
| `stash` | the pictures that were copied |
| `taskbar.txt` | there only while the taskbar is hidden |
| `timer.json` | there only during an update: the timer that was running |
| `update.json` | which version ran last, and which one you have been told about |
| `claude.json` | the last plan limits Claude Code reported |
| `crash.txt` | the last panic, if there was one; it is not sent anywhere |

Every file is written next to the old one and then swapped in, so a power cut leaves either the old or the new version.

## Trying things

- `smooth --try` starts beside the taskbar and takes no keys.
- `smooth --render <view> out.png [light] [pl] [scale=1.5] [wall=picture.jpg]` paints one view with made-up data and no window: `bar`, `home`,
  `time`, `month`, `notes`, `start`, `search`, `clips`, `clips-pictures`, `shot`, `quick`, `wifi`, `sound`, `weather`, `switcher`, `settings-look`, `widget-ai`, `pill-timer`, `update`, `updating`…
- `smooth --render layers <folder> <view>…` takes views apart: the content without the glass, icons on their own, and `layers.json` with where it all goes.
  Views can have a value there, such as `pill-volume:0.4` or `search:timer 10`. Pictures and the film are put together from these.
- `SMOOTHSYSBAR_HOME` is the data folder. Two copies with different folders can run at once.
- `SMOOTH_SCREEN=1` uses that monitor only, counted from 0; `1,2` uses both. `SMOOTH_TEST=1` is for automatic checks: the program takes neither the focus nor the clipboard.
- `cargo run -p smooth-platform --example probe -- <part>` prints what the platform layer sees.

## Left out on purpose

- An assistant to chat with: not before 1.0. It needs keys, a renderer for answers, and a good reason to be in a shell.
- Updates that install themselves: a shell should not restart in the middle of something.
- Replacing Win+Tab and virtual desktops: Windows has no public interface for them.
