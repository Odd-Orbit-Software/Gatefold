# Settings

Open **Settings** in the web UI. Gatefold saves each change at once. You do
not need a save button.

## Frame

**Orientation** is landscape or portrait. Turn the frame on the wall first,
then change the setting. The frame shows the next photo in the new
orientation.

## Quiet hours

During quiet hours, the slideshow stops and the picture stays on the frame.

![The Quiet hours group, from 23:00 to 07:00](../images/ui-settings-quiet.png)

1. Turn on **Use quiet hours**.
2. Set **From** and **To**. The default is 23:00 to 07:00. If the end time
   is before the start time, quiet hours end on the next day.
3. Optional: select a **Time zone**. The default is the time zone of the
   frame.
4. Optional: turn on **Also stop now playing**. Then music, audiobooks,
   podcasts, films and TV do not show during quiet hours. If it is off,
   they still show, and only the slideshow stops.

During quiet hours, the **Now** screen shows a **Quiet hours** row. If you
select a photo or **Next photo**, the frame still shows it.

## Buttons

The frame has four buttons on its side, A to D. Each button can do one
action. In **Buttons**, select an action for each button. The default is
**No action**.

![The Buttons group with an action for each of the four buttons](../images/ui-settings-buttons.png)

| Action | What the button does |
|---|---|
| Play or pause | Plays or pauses the player that has the frame |
| Next photo or track | During now playing, the next track or episode. Else, the next photo |
| Previous photo or track | During now playing, the previous track. Else, the photo before the current photo. Gatefold goes back up to 50 photos |
| Show photos for 30 minutes | Now playing stops for 30 minutes, and the frame shows photos. Push the button again to end this early |
| Next now-playing layout | Changes to the next layout for what plays now: music, audiobooks, podcasts, or films and TV. Films and TV episodes each have their own layout, and the button changes the layout of the one that plays. Gatefold saves the layout in Settings. A small panel (7.3" and smaller) has four layouts for music and one layout for the other kinds. Thus the button has an effect only for music there |
| Refresh the screen | Draws the current picture again, for example to clear a ghost image |
| Change the orientation | Changes between landscape and portrait. Turn the frame first |
| Show the web address and QR code | Shows the web address of the frame and a QR code for 5 minutes |
| Start quiet hours now | Quiet hours start now and stop at the end time |
| Stop quiet hours now | Quiet hours stop now and start again at the start time |

When you push a button, its letter is black in Settings for 5 seconds. This
helps you find which button is which on the frame. The line under the menus
tells you if Gatefold cannot do the action now, and why. For example,
**Next now-playing layout** does nothing when nothing plays.

A refresh takes 14 to 26 seconds. If you push a button during a refresh,
Gatefold does the action after the refresh.

### The address screen

Use **Show the web address and QR code** to open the web UI on a
new phone. Scan the code with the camera of the phone. The phone must be
on the same network as the frame.

![The address screen: SCAN TO OPEN GATEFOLD, a QR code and the address](../images/panel-address.jpg)

- The code holds the IP address of the frame. The screen also shows the
  `.local` name, for example `gatefold.local:8080`.
- The address screen also shows during quiet hours.
- While it shows, a push of any button closes it, and the frame shows the
  photo again. After 5 minutes, it closes by itself.

### Player control

While something plays, Next and Previous change the track, not the photo.
The player actions work only with Spotify Premium and Jellyfin.

| Service | Player control |
|---|---|
| Spotify | Yes, with Spotify Premium |
| Jellyfin | Yes, for players that accept remote control (the Jellyfin apps and the web player) |
| Plex, Navidrome, Audiobookshelf, Last.fm, ListenBrainz | No |

After a push, the line under the menus shows the result, for example
"Action: Next track on Jellyfin". If the command fails, the line tells you
why. The panel changes at the next poll, about 1 second later, and after
the refresh.

## Photo colour

The panel has six inks. The **Colour method** mixes them into the colours
of your photos.

| Method | What it does |
|---|---|
| **Auto** (recommended) | Gatefold measures how colourful each photo is. A colourful photo gets Pimoroni. A muted photo gets Gatefold. A photo with a large light pink, magenta or cyan area also gets Gatefold, because Pimoroni shows these colours as white |
| **Pimoroni** | Warm, deep colour. Best for bright and colourful photos |
| **Gatefold** | More detail in dark areas. Best for muted and dark photos |

A change of method prepares all photos again. To set the method for one
photo, open the page of the photo.

The method also applies to the cover of the item that plays.

## API tokens

A script, for example a home automation, can control the frame through the
JSON API with a token.

![The API tokens group with two tokens](../images/ui-settings-tokens.png)

1. In **API tokens**, type a name for the script.
2. Select **Make a token**.
3. Select **Copy**, then put the token in the script. Gatefold shows the
   token one time only.

Keep a token secret, as you keep a password. A token cannot change the
password or the tokens. To stop a script, select **Revoke** next to its
token, then select it a second time. For the API itself, read the
[API reference](../design/api.md).

## Password and log out

- To change the password, type the current password and the new password
  two times. Other phones and computers must then log in again.
- A password change does not revoke the API tokens.
- **Log out of this browser** logs out this phone or computer only.

If you forget the password, read
[Troubleshooting](troubleshooting.md#reset-the-password).

## Updates

![The Updates group: a new release, its notes and the Install button](../images/ui-settings-updates.png)

Gatefold asks GitHub for the latest release once a day. When a newer
release is available, **Updates** shows its version. **Now** also shows a
line about it. Gatefold installs nothing until you tap **Install**.

- **What is new** opens the release notes.
- **Install** downloads the release and checks its signature. Then the
  frame restarts with the new version. This takes about 2 minutes. The
  picture stays on the panel, and this page continues when the frame is
  back.
- **Check now** asks GitHub at once.

If the new version does not start, Gatefold puts back the old version and
your old settings. **Updates** then tells you what went wrong.

A frame that you installed with Gatefold 1.0.0 cannot install updates
from here. Install the next release by hand one time. Read
[Install Gatefold](install-pi.md#update-gatefold).

## About

**About** shows the version of Gatefold, the panel and the licence.
