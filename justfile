# This project's APK and package (rust.blindchess); the recipes below
# that take a game or an APK use these when none is given.
chess_apk := "android/build/blind_chess.apk"
chess := "blindchess"

# Default recipe
default:
    @just --list

# Build the chess game's APK
apk:
    android/build.sh

# Build the chess game, install it on the TV and start it
chess: apk (install chess_apk) (run chess)

# The chess game's log only (Ctrl+C to stop)
chess-log:
    adb logcat -v time SAPP:V BlindChess:V AndroidRuntime:E DEBUG:V '*:S'

connect:
    adb connect smart_tv

tv-home:
    adb shell input keyevent KEYCODE_HOME

tv-power:
    adb shell input keyevent KEYCODE_POWER
    
tv-volume-up:
	adb shell input keyevent KEYCODE_VOLUME_UP

tv-volume-down:
	adb shell input keyevent KEYCODE_VOLUME_DOWN

tv-mute:
	adb shell input keyevent KEYCODE_VOLUME_MUTE

tv-volume volume="10":
    adb shell cmd media_session volume --stream 3 --set {{volume}}

log:
    adb logcat

run game=chess:
    adb shell monkey -p $(adb shell pm list packages | grep -i "{{game}}" | sed 's/^package://' | tr -d '\r') 1
    
stop game=chess:
    adb shell pm list packages | grep -i "{{game}}"
    adb shell am force-stop $(adb shell pm list packages | grep -i "{{game}}" | head -n1 | cut -d: -f2 | tr -d '\r')
    
remove game=chess:
    adb uninstall $(adb shell pm list packages | grep -i "{{game}}" | head -n1 | cut -d: -f2 | tr -d '\r')

install apk=chess_apk:
    adb install -r -d --no-incremental {{apk}}
    
list:
    adb shell pm list packages

humble:
    adb shell pm list packages | grep -i humble
    

free:
    adb shell free -h
    
ps:
    adb shell ps -A | grep -E 'com\.'

activities:
    adb shell dumpsys activity activities | grep -E 'Hist #|Run #'

current:
    adb shell dumpsys activity activities | grep mResumedActivity

rot rotn:
    adb shell settings put system accelerometer_rotation 0
    adb shell settings put system user_rotation {{rotn}}


