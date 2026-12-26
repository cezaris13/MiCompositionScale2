Get Xiaomi Mi Composition Scale 2 weight, body fat and publish it to Fitbit / Google Health via the [Google Health API](https://developers.google.com/health).

The legacy Fitbit Web API was turned off on 2 November 2026; this version uses its replacement.

## Requirements

 * cargo
 * pkg-config (for linux)
 * libssl-dev (for linux)
 * libdbus-1-dev (for linux)

```bash
sudo make install

```
## Google Health API credentials

1. In the [Google Cloud console](https://console.cloud.google.com/), create a project and enable the **Google Health API**.
2. Configure the OAuth consent screen (user type *External*) and add your Google account as a test user.
   Add the scopes `googlehealth.health_metrics_and_measurements.readonly`, `googlehealth.health_metrics_and_measurements.writeonly` and `googlehealth.profile.readonly`.
   Don't add other APIs' scopes to the same sign-in: the Google Health API refuses tokens that carry them.
3. Create an OAuth client ID of type **Desktop app**. The program listens on `http://localhost:8080` for the redirect, so sign in from a browser on the same machine.
4. Copy the client ID and secret to `client_id` and `client_secret` in `variables.json`.

While the consent screen is in *Testing*, Google expires refresh tokens after 7 days, so the program would ask you to sign in again every week.
Publish the app (*In production*) to avoid that; an unverified app for your own account only shows a warning on sign-in.

## Profile

The body-fat formula needs sex, age and height.
Age comes from your Google Health profile and height from the newest height entry in Google Health; the API doesn't expose sex, so set `gender` (`MALE` or `FEMALE`) in `variables.json`.
Without an age or height, weight is still published and body fat is skipped.

The previous weight used for the ±3 kg sanity check is the newest weight in Google Health; with none yet, the first measurement is published without the check.

The Google account you sign in with must be linked to Google Health (Fitbit); otherwise the API answers `The account is not linked to Google Health` — link it at https://fitbit.google.com/auth/signup.

## Upgrading from the Fitbit version

Fitbit tokens don't work with Google. Add `gender` to `variables.json` and replace the client ID and secret; on the next start the program sees the old `auth_token.json` and opens the Google sign-in.
It does the same when a newer version needs a permission your current sign-in lacks.

## Usage

```bash
cp variables-template.json variables.json
vim variables.json
make run
# make debug
```

## Autostart

```bash
sudo make add-service
sudo make enable-service

```
## Help

get dev mac address:

```bash
sudo hcitool lescan
```

if u have troubleshoots, try restart u bluetooth/adapter

```bash
sudo hciconfig hci0 reset
sudo invoke-rc.d bluetooth restart
```

### Reverse Engineering RAW Schema for Mi Composition Scale 2

Payload format (year, impedance and weight are little endian):

* bytes 0 and 1: control bytes
* bytes 2 and 3: year
* byte 4: month
* byte 5: day
* byte 6: hours
* byte 7: minutes
* byte 8: seconds
* bytes 9 and 10: impedance
* bytes 11 and 12: weight (`/100` for pounds and catty, `/200` for kilograms)

Control bytes format (LSB first):

* bit 0:   unknown
* bit 1:   unknown
* bit 2:   unknown
* bit 3:   unknown
* bit 4:   unknown
* bit 5:   unknown
* bit 6:   unknown (always 1 on my scale)
* bit 7:   is pounds
* bit 8:   is empty load (no weight on scale)
* bit 9:   is catty
* bit 10:  is stabilized (weight confirmed, that's also when the weight on scale blinks)
* bit 11:  unknown
* bit 12:  unknown
* bit 13:  unknown (always 1 on my scale)
* bit 14:  have impedance (impedance bytes are set correctly)
* bit 15:  unknown
