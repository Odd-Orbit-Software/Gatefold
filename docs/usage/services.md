# Link your music and video

When a linked account plays something, the frame shows it. When playback
stops, the frame goes back to your photos.

| Service | What the frame shows |
|---|---|
| Spotify | Music and podcasts |
| Navidrome and other Subsonic servers | Music |
| Jellyfin | Music, films and TV |
| Plex | Music, films and TV |
| Audiobookshelf | Audiobooks and podcasts |
| Last.fm and ListenBrainz | Music from apps that send your plays to them, for example TIDAL, YouTube Music, Amazon Music or Deezer |

## Link an account

1. Open **Services**.
2. Select **Link an account**, then select the service.
3. Do the steps on the screen:
   - **Navidrome, Jellyfin and Audiobookshelf:** type the server address,
     the username and the password. For Audiobookshelf, the user does not
     need admin rights.
   - **Plex:** open plex.tv/link and type the code that Gatefold shows.
     Then select the server.
   - **Spotify:** make a Spotify app one time, and paste its Client ID.
     Then allow access, and paste the address of the page that does not
     load. The screen tells you each step.
   - **Last.fm:** type your Last.fm username. If the screen asks for an API
     key, make a free key on the Last.fm API page and paste it.
   - **ListenBrainz:** type your ListenBrainz username.

![The list of services in Link an account](../images/ui-link.png)

You can link more than one account, also from the same service.

Gatefold keeps the passwords and tokens encrypted on the frame, in
`secrets.bin`. It keeps a Navidrome password, because a Subsonic server
needs the password for each request. For Jellyfin, Plex, Spotify and
Audiobookshelf, Gatefold keeps a token only.

## The crate

Your accounts are records in a crate. When two accounts play at the same
time, the record nearer the front of the crate gets the frame. Record 1 is
at the front.

![The Services screen with three linked accounts in the crate](../images/ui-services.png)

- To change the order, drag a record by its handle (the two lines at the
  right). On a keyboard, select the handle and use the up and down arrows.
- Tap a record to see its details. You can rename it, turn it off, move it,
  link it again or unlink it.
- A paused account keeps the frame for 3 minutes (music) or 10 minutes
  (video), when no other account plays.

The frame shows only the name of the service, for example "Navidrome". It
never shows the name of an account. The names are for the web UI only.

## Notes for each service

### Spotify

- Spotify gives the queue, so the frame can show NEXT and THEN.
- Spotify gives the publisher and the date of a podcast episode, but no
  episode number.
- The buttons can control playback with Spotify Premium. Read
  [Player control](settings.md#player-control).

### Audiobookshelf

- Gatefold shows the audiobook or the podcast episode that the linked user
  plays, on any device.
- A player sends its position about every 10 to 15 seconds while it plays.
  When this stops for more than 45 seconds, Gatefold shows a pause.
- When the player closes the book, Gatefold shows the photos again. If a
  player stops without a close, Gatefold shows the photos after 2 hours.
- Audiobookshelf has no queue, so NEXT and THEN do not show.
- For the Off the shelf layout, Gatefold reads the titles and the authors
  of other books in the same library. The user must have access to that
  library.
- The token of an Audiobookshelf login ends after 30 days without use. If
  the frame is off for longer, link the account again.
- Gatefold reads the narrator and the series of a book. For a podcast
  episode, it reads the episode number and the date with one more request
  for each new episode.

### Last.fm and ListenBrainz

Last.fm and ListenBrainz are bridges. Your music app sends each track to
Last.fm or ListenBrainz. This is called "scrobbling". Gatefold reads the
track that plays now. Thus Gatefold can show music from a service that it
cannot read directly.

- Your music app must send the track that plays now. Some apps have a
  Last.fm setting. For other apps, use a scrobbler app, for example the Web
  Scrobbler browser extension or Pano Scrobbler on Android.
- These services give no pause and no queue. Thus PAUSED, NEXT and THEN do
  not show.
- The track goes from the frame when the scrobble ends, a short time after
  the track.
- If Spotify and Last.fm show the same music, put the account that you
  prefer nearer the front of the crate.
- On Last.fm, your recent listening must be public.
- The art comes from Last.fm, or from the Cover Art Archive for
  ListenBrainz. A track with no art shows its title on a field of colour.

## If the frame cannot find your server

The frame uses the DNS server that your router gives it. Some routers drop
a DNS answer that points to a local address, such as `192.168.1.20`. This
protection is "DNS rebinding protection". A name like `music.example.org`
can then work on your laptop but not on the frame.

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
