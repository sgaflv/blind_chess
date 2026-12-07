#!/usr/bin/env bash
# Builds a signed APK of the game for Android TV (and phones):
#   android/build/blind_chess.apk
#
# Needs: Rust targets aarch64-linux-android and armv7-linux-androideabi,
# the Android SDK with build-tools 34, platform android-34 and an NDK, and a JDK.
# Install them with:
#   rustup target add aarch64-linux-android armv7-linux-androideabi
#   sdkmanager "ndk;27.2.12479018" "platforms;android-34" "build-tools;34.0.0"
#
# The APK is signed with a debug key (android/debug.keystore, created on the
# first build, password "android"). Install with:
#   adb install -r android/build/blind_chess.apk
set -euo pipefail

cd "$(dirname "$0")"
SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
NDK="${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | sort -V | tail -1)}"
BUILD_TOOLS="$SDK/build-tools/34.0.0"
ANDROID_JAR="$SDK/platforms/android-34/android.jar"
TOOLCHAIN="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
# d8 from build-tools 34 crashes on classes from JDK 21's javac; the one in
# the command-line tools is newer and works.
D8="$SDK/cmdline-tools/latest/bin/d8"
[ -x "$D8" ] || D8="$BUILD_TOOLS/d8"
MIN_SDK=21
OUT=build

for f in "$BUILD_TOOLS/aapt2" "$ANDROID_JAR" "$TOOLCHAIN/clang"; do
    [ -e "$f" ] || { echo "missing: $f (see the comment at the top of build.sh)" >&2; exit 1; }
done

rm -rf "$OUT"
mkdir -p "$OUT/apk" "$OUT/classes"

echo "== Rust library"
# rust target | Android ABI | NDK clang prefix
for row in \
    "aarch64-linux-android arm64-v8a aarch64-linux-android" \
    "armv7-linux-androideabi armeabi-v7a armv7a-linux-androideabi"; do
    read -r target abi clang <<<"$row"
    var=$(echo "$target" | tr 'a-z-' 'A-Z_')
    export "CARGO_TARGET_${var}_LINKER=$TOOLCHAIN/${clang}${MIN_SDK}-clang"
    export "CC_${target//-/_}=$TOOLCHAIN/${clang}${MIN_SDK}-clang"
    export "AR_${target//-/_}=$TOOLCHAIN/llvm-ar"
    cargo build --release --target "$target"
    mkdir -p "$OUT/apk/lib/$abi"
    cp "target/$target/release/libblind_chess.so" "$OUT/apk/lib/$abi/"
done

echo "== Java"
javac -nowarn -Xlint:-options -source 8 -target 8 -bootclasspath "$ANDROID_JAR" \
    -d "$OUT/classes" $(find java -name '*.java')
"$D8" --release --min-api "$MIN_SDK" --lib "$ANDROID_JAR" \
    --output "$OUT/apk" $(find "$OUT/classes" -name '*.class')

echo "== Resources and manifest"
"$BUILD_TOOLS/aapt2" compile --dir res -o "$OUT/res.zip"
"$BUILD_TOOLS/aapt2" link -o "$OUT/unsigned.apk" -I "$ANDROID_JAR" \
    --manifest AndroidManifest.xml "$OUT/res.zip" \
    --min-sdk-version "$MIN_SDK" --target-sdk-version 34 \
    --version-code 1 --version-name 0.1.0

echo "== Package"
(cd "$OUT/apk" && "$BUILD_TOOLS/aapt" add ../unsigned.apk classes.dex lib/*/libblind_chess.so >/dev/null)
"$BUILD_TOOLS/zipalign" -p -f 4 "$OUT/unsigned.apk" "$OUT/aligned.apk"

echo "== Sign"
if [ ! -f debug.keystore ]; then
    keytool -genkeypair -keystore debug.keystore -storepass android -keypass android \
        -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 \
        -dname "CN=Android Debug,O=Android,C=US"
fi
"$BUILD_TOOLS/apksigner" sign --ks debug.keystore --ks-pass pass:android --key-pass pass:android \
    --out "$OUT/blind_chess.apk" "$OUT/aligned.apk"
"$BUILD_TOOLS/apksigner" verify "$OUT/blind_chess.apk"

echo "Built $(pwd)/$OUT/blind_chess.apk"
echo "Install: adb install -r $(pwd)/$OUT/blind_chess.apk"
