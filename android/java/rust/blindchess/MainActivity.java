package rust.blindchess;

// Based on miniquad's MainActivity.java template (MIT/Apache-2.0), with
// text-to-speech for the coach and TV-remote friendly key handling added.

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.graphics.Color;
import android.os.Build;
import android.os.Bundle;
import android.speech.tts.TextToSpeech;
import android.speech.tts.Voice;
import android.util.Log;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.Window;
import android.view.WindowManager.LayoutParams;
import android.view.inputmethod.InputMethodManager;
import android.widget.LinearLayout;

import java.util.ArrayList;
import java.util.Locale;
import java.util.Set;

import quad_native.QuadNative;

class QuadSurface extends SurfaceView
        implements View.OnTouchListener, View.OnKeyListener, SurfaceHolder.Callback {

    public QuadSurface(Context context) {
        super(context);
        getHolder().addCallback(this);
        setFocusable(true);
        setFocusableInTouchMode(true);
        requestFocus();
        setOnTouchListener(this);
        setOnKeyListener(this);
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        QuadNative.surfaceOnSurfaceCreated(holder.getSurface());
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        QuadNative.surfaceOnSurfaceDestroyed(holder.getSurface());
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        QuadNative.surfaceOnSurfaceChanged(holder.getSurface(), width, height);
    }

    @Override
    public boolean onTouch(View v, MotionEvent event) {
        int action = event.getActionMasked();
        switch (action) {
            case MotionEvent.ACTION_MOVE:
                for (int i = 0; i < event.getPointerCount(); i++) {
                    QuadNative.surfaceOnTouch(event.getPointerId(i), 0, event.getX(i), event.getY(i));
                }
                break;
            case MotionEvent.ACTION_UP:
                QuadNative.surfaceOnTouch(event.getPointerId(0), 1, event.getX(0), event.getY(0));
                break;
            case MotionEvent.ACTION_DOWN:
                QuadNative.surfaceOnTouch(event.getPointerId(0), 2, event.getX(0), event.getY(0));
                break;
            case MotionEvent.ACTION_POINTER_UP: {
                int i = event.getActionIndex();
                QuadNative.surfaceOnTouch(event.getPointerId(i), 1, event.getX(i), event.getY(i));
                break;
            }
            case MotionEvent.ACTION_POINTER_DOWN: {
                int i = event.getActionIndex();
                QuadNative.surfaceOnTouch(event.getPointerId(i), 2, event.getX(i), event.getY(i));
                break;
            }
            case MotionEvent.ACTION_CANCEL:
                for (int i = 0; i < event.getPointerCount(); i++) {
                    QuadNative.surfaceOnTouch(event.getPointerId(i), 3, event.getX(i), event.getY(i));
                }
                break;
            default:
                break;
        }
        return true;
    }

    @Override
    public boolean onKey(View v, int keyCode, KeyEvent event) {
        // Leave volume to the system, so the remote can still change it.
        switch (keyCode) {
            case KeyEvent.KEYCODE_VOLUME_UP:
            case KeyEvent.KEYCODE_VOLUME_DOWN:
            case KeyEvent.KEYCODE_VOLUME_MUTE:
                return false;
            default:
                break;
        }
        // Everything else, Back included, goes to the game: the D-pad
        // arrives as arrow keys and OK as Enter.
        if (event.getAction() == KeyEvent.ACTION_DOWN && keyCode != 0) {
            QuadNative.surfaceOnKeyDown(keyCode);
        }
        if (event.getAction() == KeyEvent.ACTION_UP && keyCode != 0) {
            QuadNative.surfaceOnKeyUp(keyCode);
        }
        return true;
    }
}

public class MainActivity extends Activity {
    private QuadSurface view;

    private TextToSpeech tts;
    private boolean ttsReady = false;
    /** Lines asked for before the speech engine was ready: {text, lang, female}. */
    private final ArrayList<String[]> ttsPending = new ArrayList<>();
    private String ttsVoiceKey = "";
    private int ttsLine = 0;

    static {
        System.loadLibrary("blind_chess");
    }

    @Override
    public void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        requestWindowFeature(Window.FEATURE_NO_TITLE);
        getWindow().addFlags(LayoutParams.FLAG_KEEP_SCREEN_ON);

        view = new QuadSurface(this);
        LinearLayout layout = new LinearLayout(this);
        layout.setBackgroundColor(Color.BLACK);
        layout.addView(view);
        setContentView(layout);

        tts = new TextToSpeech(this, new TextToSpeech.OnInitListener() {
            @Override
            public void onInit(final int status) {
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        ttsReady = status == TextToSpeech.SUCCESS;
                        Log.i("BlindChess", "text-to-speech ready: " + ttsReady);
                        if (ttsReady) {
                            for (String[] line : ttsPending) {
                                speakNow(line[0], line[1], line[2].equals("1"));
                            }
                        }
                        ttsPending.clear();
                    }
                });
            }
        });

        QuadNative.activityOnCreate(this);
    }

    @Override
    protected void onResume() {
        super.onResume();
        QuadNative.activityOnResume();
    }

    @Override
    protected void onPause() {
        super.onPause();
        if (tts != null) {
            tts.stop();
        }
        QuadNative.activityOnPause();
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        if (tts != null) {
            tts.shutdown();
        }
        QuadNative.activityOnDestroy();
    }

    // ---- called by miniquad through JNI (from its MainActivity template) ----

    public void setFullScreen(final boolean fullscreen) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                View decorView = getWindow().getDecorView();
                if (fullscreen) {
                    getWindow().setFlags(LayoutParams.FLAG_LAYOUT_NO_LIMITS, LayoutParams.FLAG_LAYOUT_NO_LIMITS);
                    if (Build.VERSION.SDK_INT >= 28) {
                        getWindow().getAttributes().layoutInDisplayCutoutMode =
                                LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
                    }
                    if (Build.VERSION.SDK_INT >= 30) {
                        getWindow().setDecorFitsSystemWindows(false);
                    } else {
                        decorView.setSystemUiVisibility(View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                                | View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
                    }
                } else if (Build.VERSION.SDK_INT >= 30) {
                    getWindow().setDecorFitsSystemWindows(true);
                } else {
                    decorView.setSystemUiVisibility(0);
                }
            }
        });
    }

    public void showKeyboard(final boolean show) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                if (show) {
                    imm.showSoftInput(view, 0);
                } else {
                    imm.hideSoftInputFromWindow(view.getWindowToken(), 0);
                }
            }
        });
    }

    public String getClipboardText() {
        ClipboardManager clipboard = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        ClipData clip = clipboard.hasPrimaryClip() ? clipboard.getPrimaryClip() : null;
        if (clip == null || clip.getItemCount() < 1 || clip.getItemAt(0).getText() == null) {
            return null;
        }
        return clip.getItemAt(0).getText().toString();
    }

    public void setClipboardText(String text) {
        ClipboardManager clipboard = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        clipboard.setPrimaryClip(ClipData.newPlainText("label", text));
    }

    // ---- called by the game through JNI (src/speech.rs) --------------------

    /** Queues a line to be spoken after the ones already queued. */
    public void speak(final String text, final String lang, final boolean female) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (ttsReady) {
                    speakNow(text, lang, female);
                } else if (tts != null) {
                    ttsPending.add(new String[] {text, lang, female ? "1" : "0"});
                }
            }
        });
    }

    /** Cuts the current line short and drops the queue. */
    public void stopSpeech() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                ttsPending.clear();
                if (tts != null) {
                    tts.stop();
                }
            }
        });
    }

    private void speakNow(String text, String lang, boolean female) {
        chooseVoice(lang, female);
        tts.speak(text, TextToSpeech.QUEUE_ADD, null, "line" + (ttsLine++));
    }

    /**
     * Picks a voice for the language, of the wanted gender where the engine
     * says which is which (in the voice name); otherwise the default voice,
     * pitched lower for a male voice.
     */
    private void chooseVoice(String lang, boolean female) {
        String key = lang + (female ? "/f" : "/m");
        if (key.equals(ttsVoiceKey)) {
            return;
        }
        ttsVoiceKey = key;
        Locale locale = lang.equals("ru") ? new Locale("ru", "RU") : Locale.US;
        tts.setLanguage(locale);

        Voice match = null;
        Set<Voice> voices = tts.getVoices();
        if (voices != null) {
            for (Voice v : voices) {
                if (!v.getLocale().getLanguage().equals(locale.getLanguage())) {
                    continue;
                }
                Set<String> features = v.getFeatures();
                if (features != null && features.contains(TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED)) {
                    continue;
                }
                String name = v.getName().toLowerCase(Locale.ROOT);
                boolean isFemale = name.contains("female");
                boolean isMale = !isFemale && name.contains("male");
                if (female ? isFemale : isMale) {
                    match = v;
                    break;
                }
            }
        }
        if (match != null) {
            tts.setVoice(match);
            tts.setPitch(1.0f);
        } else {
            tts.setPitch(female ? 1.0f : 0.75f);
        }
    }
}
