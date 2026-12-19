# Use the web UI

The web UI is the control panel of the frame. Open it on a phone or a
computer on the same network as the frame:

```text
http://gatefold.local:8080
```

If `gatefold.local` does not open, use the IP address of the Pi, for example
`http://192.168.1.104:8080`.

The first time, the web UI asks for a setup code and a new password. Read
[serve.md](serve.md), step 3.

## Screens

The web UI has four screens. On a phone, the tabs are at the bottom. On a
computer, they are at the top.

| Screen | What it shows |
|---|---|
| **Now** | The photo on the frame, in the six panel colours. Under it, the state in words, the time of the next photo, and the last refresh. **Next photo** shows the next photo now. |
| **Photos** | All photos, newest first. Each photo has a catalogue number, for example GF-0007. **Add photos** opens the camera roll on a phone. |
| **Services** | The linked music and video accounts, as records in a crate. Record 1 is at the front. |
| **Settings** | The frame, the slideshow, the refresh speed, the now-playing layout, the photo colour and the password. Gatefold saves each change at once. |

## Add photos

1. Open **Photos**.
2. Tap **Add photos** and select one or more photos.

Gatefold accepts JPEG, PNG, WebP and HEIC files of 50 MB or less. HEIC
photos need the `heif-dec` program. The install script installs it (Debian
package `libheif-examples`). Gatefold prepares each photo
for the panel in about 12 seconds on a Pi Zero 2 W. During this time, the
photo shows "Preparing".

## Change one photo

Tap a photo in **Photos** to open its page.

- **Crop:** tap or drag on the photo. The frame keeps the window around that
  point. Set the crop for landscape and for portrait. Gatefold then prepares
  the photo again.
- **In the slideshow:** turn this off to keep a photo but not show it.
- **Show on the frame now:** shows this photo at the next refresh.
- **Colour method:** Pimoroni or Gatefold for this photo only. Read
  [render.md](../design/render.md).
- **Delete photo:** tap it two times. A delete cannot be undone.

## Link an account

1. Open **Services**.
2. Select **Link an account**, then select the service.
3. Do the steps on the screen:
   - **Navidrome**, **Jellyfin** and **Audiobookshelf:** type the server
     address, the username and the password. For Audiobookshelf, the user
     does not need admin rights.
   - **Plex:** open plex.tv/link and type the code that Gatefold shows.
     Then select the server.
   - **Spotify:** make a Spotify app one time, and paste its Client ID.
     Then allow access and paste the address of the page that does not
     load. The screen tells you each step.
   - **Last.fm:** type your Last.fm username. If the screen asks for an API
     key, make a free key on the Last.fm API page, and paste it.
   - **ListenBrainz:** type your ListenBrainz username.

You can link more than one account, also from the same service.

Gatefold keeps the passwords and tokens encrypted on the frame
(`secrets.bin`). Gatefold keeps a Navidrome password, because Subsonic
logins need it for each request. For Jellyfin, Plex, Spotify and
Audiobookshelf, Gatefold keeps a token only.

### Audiobookshelf

- Gatefold shows the audiobook or the podcast episode that the linked user
  plays, on any device.
- A player sends its position about every 10 to 15 seconds while it plays.
  When this stops for more than 45 seconds, Gatefold shows a pause.
- When the player closes the book, Gatefold shows the photos again. If a
  player stops without a close, Gatefold shows the photos after 2 hours.
- Audiobookshelf has no queue, so NEXT and THEN do not show.
- The token of an Audiobookshelf login ends after 30 days without use. If
  the frame is off for longer, link the account again.
- Gatefold reads the narrator and the series of a book. For a podcast
  episode, it reads the episode number and the date with one more request
  for each new episode.

### Last.fm and ListenBrainz

Last.fm and ListenBrainz are bridges. Your music app sends each track to
Last.fm or ListenBrainz ("scrobbling"). Gatefold reads the track that plays
now. Thus Gatefold can show music from a service that it cannot read
directly, for example TIDAL, YouTube Music, Amazon Music or Deezer.

- Your music app must send the track that plays now. Some apps have a
  Last.fm setting. For other apps, use a scrobbler app, for example the Web
  Scrobbler browser extension or Pano Scrobbler on Android.
- These services give no pause state and no queue. Thus PAUSED, NEXT and
  THEN do not show.
- The track goes from the frame when the scrobble ends, a short time after
  the track.
- If Spotify and Last.fm show the same music, put the account that you
  prefer nearer the front of the crate.
- On Last.fm, your recent listening must be public.
- The art comes from Last.fm, or from the Cover Art Archive for
  ListenBrainz. A track with no art shows its title on a field of colour.

### If the frame cannot find the server

The frame uses the DNS server that your router gives it. Some routers
drop a DNS answer that points to a local address, such as `192.168.1.20`.
This protection is "DNS rebinding protection". A name like
`music.example.org` can then work on your laptop and not on the frame.

Do one of these steps:

- Add the name to the DNS of your router, or add an exception for your
  domain.
- Set a different DNS server on the frame. For example, with
  NetworkManager:

  ```sh
  sudo nmcli con mod "CONNECTION" ipv4.dns "9.9.9.9 149.112.112.112" ipv4.ignore-auto-dns yes
  sudo nmcli dev reapply wlan0
  ```

The service log (`journalctl -u gatefold`) shows each login step that
fails.

## The crate

When two accounts play at the same time, the record nearer the front of the
crate gets the frame.

- To change the order, drag a record by its handle (the two lines at the
  right). On a keyboard, select the handle and use the up and down arrows.
- Tap a record to see its details. You can rename it, turn it off, move it,
  link it again or unlink it.
- A paused account keeps the frame for 3 minutes (music) or 10 minutes
  (video). It keeps the frame only when no other account plays.

The panel never shows account names. The names are for the web UI only.

## Now playing on the frame

When an account plays music, the frame shows it in the layout that you
select in **Settings**. When playback stops, the frame shows the photo that
playback interrupted. The slideshow then continues.

| Layout | What it shows |
|---|---|
| **Tour Bill** | A gig poster. The ground is one ink from the cover. The title is in very large capitals and the artist is in a second ink. FROM, NEXT and THEN are in a list under the title. A black band at the foot shows the service. |
| **Centre Label** | A record half out of its sleeve. The cover is the sleeve. The title and the artist are on the centre label. The rim shows the service and the next track. |
| **Riso Print** | Two inks on white. A frame in the second ink is a small distance out of register with the cover. The lines of the title change between the two inks. |
| **Standard** | The cover in the centre, on a dark blur of the cover. |

Each layout has a landscape version and a portrait version.

- After a change of track, Gatefold waits 3 seconds before the refresh.
  When you skip several tracks quickly, only the last track goes to the
  panel.
- NEXT and THEN come from the queue of the service. Spotify and Jellyfin
  give the queue. Navidrome gives it only when the player saves its play
  queue. Plex does not give it.
- **Change before the next track** is a setting. It is on by default. The
  service must give NEXT and the length of the track. Then the refresh of
  the next track starts before the current track ends. The next track is then on
  the frame when it starts. If you skip or change the order, Gatefold does
  one more refresh to correct the frame. Gatefold does not do this for a
  track shorter than the refresh time plus 15 seconds.
- A pause shows the word PAUSED. A change to the next track alone does not
  cause a refresh.
- Each music refresh uses the music speed (default 78).
- The frame shows only the service name, for example "Navidrome". It never
  shows the account name.
- Audiobooks, podcasts, films and TV have their own layouts. Read the
  sections below.

### Album mode

Album mode is off by default. To set it, open **Settings → Now-playing
layout** and turn on **Album mode**.

When an album plays track after track, the frame shows the album. The
album name is the headline, with the artist of the album. The frame does
not refresh at each track. It refreshes when a track from a different
album starts.

- Gatefold sees an album from two tracks of the same album: the current
  track and the next track in the queue, or the track before.
- Spotify gives the queue, so the first track already shows the album.
  Navidrome and Plex give no queue, and Jellyfin gives it only for some
  players. With no queue, the first track shows the track, and the second
  track shows the album.
- A playlist in shuffle still shows each track, because its tracks come
  from different albums.
- For a compilation, the frame shows the artist of the album, for example
  "Various Artists", when the service gives it.
- In album mode, the frame does not show NEXT and THEN.

### Audiobooks and podcasts

Audiobooks and podcast episodes have their own layouts. Select them in
**Settings → Audiobook and podcast layout**.

| Layout | For | What it shows |
|---|---|---|
| **Listing** | Audiobooks and podcasts | A radio-guide listing. The cover is at the left. A slab of one ink from the cover shows the series and the part, or the show and the episode number. The title is in very large capitals. Under it are READ BY and WRITTEN BY, or FROM and OUT. |
| **Off the shelf** | Audiobooks | The book is out of its shelf. The title reads down its spine. The number in the series is at the foot of the spine. |
| **Admit One** | Podcasts | An admission ticket. The stub shows the episode number. If the show has no numbers, the stub shows the date. |

- The default for audiobooks is Listing. The default for podcasts is
  Admit One.
- The frame shows only the credits that the service gives. Spotify gives
  the publisher and the date of an episode, but no episode number.
  Audiobookshelf gives the narrator, the series and the episode number.
- A pause shows the word PAUSED.
- If an item has no cover art, the frame prints its title on a field of
  colour in place of the art. The music layouts show a record.
- Gatefold does not start the refresh of the next item early for
  audiobooks and podcasts.

### Films and TV

Films and TV episodes have their own layouts. Select one in
**Settings → Film and TV layout**. Each layout shows the full poster. For a
TV episode, the poster is the poster of the series.

| Layout | What it shows |
|---|---|
| **Pick of the day** | A TV-guide page. The show or the film is the headline. A box in one ink from the poster shows the series and the episode, with the episode title. A ruled row shows the year, the runtime and the rating. This is the default. |
| **Lobby one-sheet** | The poster in a black frame, on a ground of one ink from the poster. NOW SHOWING, the title and a billing block with the year, the runtime and the rating are beside it. |
| **Rental tape** | The poster is the box of a rental tape. The VHS tape sits behind the box. The label on the tape shows the episode or the film. The line under the headline shows the year, the rating and the runtime. In portrait, a rental card under the tape lists the title, the episode, the year, the rating and the runtime. A stamp shows NOW WATCHING or PAUSED. |

- The frame shows only the values that Jellyfin or Plex gives.
- **Series mode** is off by default. Turn it on in **Settings → Film and TV
  layout**. For a TV show, the frame then shows the show and its series
  number, for example "SERIES 2", not each episode. It refreshes only at a
  new series or a new show. Films do not change.
- The frame does not show the time when the film ends. A pause would make
  that time wrong, and a correction would cost one more refresh.
- A pause shows the word PAUSED.

## Refresh speed

The speeds have the names of record speeds:

| Speed | Panel speed | Result |
|---|---|---|
| 33⅓ | NORMAL | Best colour. About 26 s. |
| 45 | MEDIUM | Balanced. About 23 s. |
| 78 | FAST | Fastest. About 14 s, with less colour. |

The times are for a panel that was idle for more than a minute. A panel that
refreshed less than 20 seconds before is faster.

There are four speed settings: photos, music, audiobooks and podcasts, and
films and TV. Audiobooks, podcasts, films and TV change less often than
music. Thus their default is 33⅓, for the best colour. The default for
music is 78.

## Quiet hours

During quiet hours, the slideshow stops. The picture stays on the frame.

1. Open **Settings**.
2. Turn on **Use quiet hours**.
3. Set **From** and **To**. The default is 23:00 to 07:00. If the end time is
   before the start time, quiet hours end on the next day.
4. Optional: select a **Time zone**. The default is the time zone of the
   frame.
5. Optional: turn on **Also stop now playing**. Then music, audiobooks,
   podcasts, films and TV do not show during quiet hours. If it is off, they
   still show, and only the slideshow stops.

During quiet hours, the **Now** screen shows a **Quiet hours** row. If you
select a photo or **Next photo**, the frame shows it.

## Live updates

The web UI receives each change from the frame at once, for example the end
of a refresh. If the connection stops, the top bar shows "Connecting to the
frame". The web UI connects again without your help.

## Buttons

The frame has four buttons on its side, A to D. Each button can do one
action.

1. Open **Settings**.
2. In **Buttons**, select an action for each button. The default is **No
   action**.

| Action | What the button does |
|---|---|
| Play or pause | Plays or pauses the player that has the screen |
| Next photo or track | During now playing: the next track or episode. Else: the next photo |
| Previous photo or track | During now playing: the previous track. Else: the photo before the current photo. Gatefold goes back up to 50 photos |
| Show photos for 30 minutes | Now playing stops for 30 minutes, and the frame shows photos. Push the button again to end this early |
| Next now-playing layout | Changes to the next layout for what plays now: music, audiobooks, podcasts, or films and TV. Gatefold saves the layout in Settings |
| Refresh the screen | Draws the current picture again, for example to clear a ghost image |
| Change the orientation | Changes between landscape and portrait. Turn the frame first |
| Show the web address and QR code | Shows the web address of the frame and a QR code for 5 minutes. Scan the code with the camera of a phone to open the web UI |
| Start quiet hours now | Quiet hours start now and stop at the end time |
| Stop quiet hours now | Quiet hours stop now and start again at the start time |

When you push a button, its letter is black in Settings for 5 seconds.
Thus you can find each button on the frame. The line under the menus tells
you if Gatefold cannot do the action now, and why. For example, **Next
now-playing layout** does nothing when nothing plays.

The address screen shows also during quiet hours. While it shows, a push
of any button closes it, and the frame shows the photo again. The phone
must be on the same network as the frame. The code holds the IP address of
the frame. The screen also shows the `.local` name, for example
`gatefold.local:8080`.

### Player control

While something plays, Next and Previous change the track, not the photo.
The player actions work only with Spotify Premium and Jellyfin.

| Service | Player control |
|---|---|
| Spotify | Yes, with Spotify Premium. Accounts linked before this feature must link again: open **Services** and link the account again |
| Jellyfin | Yes, for players that accept remote control (the Jellyfin apps and the web player) |
| Plex, Navidrome, Audiobookshelf, Last.fm, ListenBrainz | No |

After a push, the line under the menus shows the result, for example
"Action: Next track on Jellyfin". If the command fails, the line tells you
why. The panel changes at the next poll, about 1 second later, and after
the refresh.

A refresh takes 14 to 26 seconds. If you push a button during a refresh,
Gatefold does the action after the refresh.

## API tokens

A script, for example a home automation, can use the JSON API with a token.

1. Open **Settings**.
2. In **API tokens**, type a name for the script.
3. Select **Make a token**.
4. Select **Copy**, then put the token in the script. Gatefold does not show
   the token again.

To stop a script, select **Revoke** next to its token, then select it again.
Select **Done** to hide the new token. A token cannot change the password or the tokens. Read
`docs/usage/serve.md` for the API.

## Log out

Open **Settings**, then select **Log out of this browser**. A password change
logs out all other phones and computers. It does not revoke the API tokens.
