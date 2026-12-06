package com.hsh88888.rustpet;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.ConsoleMessage;
import android.webkit.JavascriptInterface;
import android.webkit.WebChromeClient;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.widget.TextView;

/**
 * 진짜 Three.js WebGL 3D 세계를 그리는 화면.
 *
 * <p>로컬 에셋(`assets/pet3d.html` + `assets/three.min.js` + `assets/pet3d.js`)만 쓰므로
 * 인터넷이 막힌 폰에서도 그대로 돌아간다. 러스트 엔진이 만들어 준 월드 스냅샷(JSON)을
 * {@link #push(String, boolean)} 로 WebView 에 넘기면, 화면 쪽(60fps)이 알아서 보간해
 * 로봇을 움직이고, 로봇끼리의 기계 신호 대화를 광신호·비프로 연출한다.</p>
 *
 * <p>화면은 원형/사각형 토글 없이 **둥근 모서리의 풀폭 뷰포트 하나**다. 그 아래 상태 줄·
 * 신호 줄과 겹치지 않도록 레이아웃에서 자기 몫(weight 1)만 차지한다.</p>
 */
public class Pet3DView extends FrameLayout {
    public interface OnPetTap {
        void onPetTap(int petIndex);
    }

    public interface OnFullscreen {
        void onToggle();
    }

    public interface OnVisit {
        void onVisit(int petIndex);
    }

    /** 하단 바 입력창이 보낸 말 */
    public interface OnSay {
        void onSay(String text);
    }

    /** [가르치기] — 감정 고르기 대화상자 */
    public interface OnTeach {
        void onTeach();
    }

    /** [말하기] — 음성 인식 */
    public interface OnMic {
        void onMic();
    }

    /** 상단 칩 — 24시간 백그라운드 켜고 끄기 */
    public interface OnToggleService {
        void onToggleService();
    }

    /** 관찰자 모드 — 시스템 바까지 숨긴다 */
    public interface OnObserver {
        void onObserver(boolean on);
    }

    /** 뒤로 가기 */
    public interface OnBack {
        void onBack();
    }

    /** 화면이 닫을 것이 없을 때 앱을 끝낸다 */
    public interface OnExit {
        void onExit();
    }

    private static final String TAG = "Pet3D";
    private static final String PAGE = "file:///android_asset/pet3d.html";

    private final Handler ui = new Handler(Looper.getMainLooper());
    private final WebView web;
    private final TextView fallback;

    private volatile boolean ready = false;
    private String pendingJson = null;
    private String lastJson = null;
    private WorldSnapshot world;
    private OnPetTap tapListener;
    private OnFullscreen fullscreenListener;
    private OnVisit visitListener;
    private OnSay sayListener;
    private OnTeach teachListener;
    private OnMic micListener;
    private OnToggleService serviceListener;
    private OnObserver observerListener;
    private OnBack backListener;
    private OnExit exitListener;
    private final GradientDrawable frame;
    private final float corner;
    private int selected = 0;
    private boolean focus = false;
    private boolean listening = false;
    private boolean hud = false;
    private boolean serviceOn = false;
    private boolean destroyed = false;

    @SuppressLint({"SetJavaScriptEnabled", "AddJavascriptInterface"})
    public Pet3DView(Context context) {
        super(context);
        // 둥근 모서리 뷰포트 — 3D 화면이 상태 줄과 섞이지 않게 한 덩어리로 잘라 낸다.
        float radius = 18f * getResources().getDisplayMetrics().density;
        corner = radius;
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(0xFFF4E3C4);
        bg.setCornerRadius(radius);
        frame = bg;
        setBackground(bg);
        setClipToOutline(true);

        // WebGL 을 못 쓰는 기기에서는 이 안내가 보인다(앱은 계속 돈다).
        fallback = new TextView(context);
        fallback.setText("3D 화면을 준비하는 중…");
        fallback.setTextSize(12f);
        fallback.setTextColor(0xFF8C8496);
        fallback.setGravity(android.view.Gravity.CENTER);
        FrameLayout.LayoutParams flp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT);
        addView(fallback, flp);

        web = new WebView(context);
        web.setBackgroundColor(Color.TRANSPARENT);
        web.setVisibility(View.INVISIBLE);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setAllowFileAccess(true);
        s.setAllowContentAccess(false);
        s.setMediaPlaybackRequiresUserGesture(false);
        s.setCacheMode(WebSettings.LOAD_NO_CACHE);
        s.setSupportZoom(false);
        s.setBuiltInZoomControls(false);
        s.setUseWideViewPort(true);
        s.setLoadWithOverviewMode(true);
        web.setVerticalScrollBarEnabled(false);
        web.setHorizontalScrollBarEnabled(false);
        web.setOverScrollMode(View.OVER_SCROLL_NEVER);
        web.addJavascriptInterface(new Bridge(), "PetBridge");
        web.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageFinished(WebView view, String url) {
                ready = true;
                run("window.RustPet&&window.RustPet.set24h(" + serviceOn + ")");
                if (pendingJson != null) {
                    String json = pendingJson;
                    pendingJson = null;
                    push(json, false);
                }
            }
        });
        web.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onConsoleMessage(ConsoleMessage m) {
                Log.i(TAG, m.message() + " @" + m.lineNumber());
                return true;
            }
        });
        addView(web, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        web.loadUrl(PAGE);
    }

    public void setOnPetTap(OnPetTap listener) {
        this.tapListener = listener;
    }

    public void setOnFullscreen(OnFullscreen listener) {
        this.fullscreenListener = listener;
    }

    public void setOnVisit(OnVisit listener) {
        this.visitListener = listener;
    }

    public void setOnSay(OnSay listener) {
        this.sayListener = listener;
    }

    public void setOnTeach(OnTeach listener) {
        this.teachListener = listener;
    }

    public void setOnMic(OnMic listener) {
        this.micListener = listener;
    }

    public void setOnToggleService(OnToggleService listener) {
        this.serviceListener = listener;
    }

    public void setOnObserver(OnObserver listener) {
        this.observerListener = listener;
    }

    public void setOnBack(OnBack listener) {
        this.backListener = listener;
    }

    public void setOnExit(OnExit listener) {
        this.exitListener = listener;
    }

    /** 상단 칩의 24시간 켜짐/꺼짐 표시를 맞춘다. */
    public void setServiceOn(boolean on) {
        serviceOn = on;
        run("window.RustPet&&window.RustPet.set24h(" + on + ")");
    }

    /** 화면 위 짧은 안내. */
    public void toast(String text) {
        if (text == null) return;
        String esc = text.replace("\\", "\\\\").replace("'", "\\'").replace("\n", " ");
        run("window.RustPet&&window.RustPet.toast('" + esc + "')");
    }

    /** 상단 칩·하단 바에 보여 줄 한 줄(마을 요약). */
    public void setChrome(String line) {
        if (line == null) return;
        String esc = line.replace("\\", "\\\\").replace("'", "\\'").replace("\n", " ");
        run("window.RustPet&&window.RustPet.setChrome('" + esc + "')");
    }

    /** 음성 인식 결과를 화면 쪽 입력창에 채운다. */
    public void heardText(String text) {
        if (text == null) return;
        String esc = text.replace("\\", "\\\\").replace("'", "\\'").replace("\n", " ");
        run("window.RustPet&&window.RustPet.heardText('" + esc + "')");
    }

    /** 말하는 중 부분 결과 미리보기. */
    public void partialText(String text) {
        if (text == null) return;
        String esc = text.replace("\\", "\\\\").replace("'", "\\'").replace("\n", " ");
        run("window.RustPet&&window.RustPet.partialText('" + esc + "')");
    }

    /** 말하기 버튼 상태(듣는 중) */
    public void setMicState(boolean on) {
        run("window.RustPet&&window.RustPet.setMicState(" + on + ")");
    }

    /** 뒤로 가기 — 관찰자 모드 해제·건물 밖으로·집중 해제 순서 */
    public void back() {
        run("window.RustPet&&window.RustPet.back()");
    }

    /** 전체 화면이면 모서리를 펴고, 화면 안 버튼 모양을 바꾼다. */
    public void setFullscreen(boolean on) {
        run("window.RustPet&&window.RustPet.setFullscreen(" + on + ")");
    }

    public void setRounded(boolean on) {
        frame.setCornerRadius(on ? corner : 0f);
        run("(function(){var s=document.getElementById('stage');if(s)s.style.borderRadius='" + (on ? "18px" : "0") + "';})()");
    }

    /** 러스트 엔진 스냅샷(JSON)을 화면에 넘긴다. animate=false 면 즉시 이동. */
    public void setWorld(String json, WorldSnapshot parsed, boolean animate) {
        if (json == null) return;
        lastJson = json;
        if (parsed != null && parsed.ok) {
            world = parsed;
            selected = parsed.selected;
        }
        if (ready) {
            push(json, animate);
        } else {
            pendingJson = json;
        }
    }

    private void push(String json, boolean animate) {
        if (destroyed) return;
        // 엔진 JSON 은 우리가 만든 것이라 그대로 JS 객체 리터럴로 넣어도 안전하다.
        run("window.RustPet&&window.RustPet.setWorld(" + json + "," + (animate ? "true" : "false") + ")");
        if (hud) run("window.RustPet&&window.RustPet.setHud(true)");
        run("(function(){var e=document.getElementById('err');if(e&&!e.hidden){e.hidden=true;}})()");
        if (fallback.getVisibility() == View.VISIBLE) {
            web.setVisibility(View.VISIBLE);
            fallback.setVisibility(View.GONE);
        }
    }

    private void run(final String js) {
        ui.post(new Runnable() {
            @Override
            public void run() {
                if (destroyed || !ready) return;
                try {
                    web.evaluateJavascript(js, null);
                } catch (RuntimeException e) {
                    Log.w(TAG, "js 실패: " + e.getMessage());
                }
            }
        });
    }

    public WorldPet pet(int index) {
        return world == null ? null : world.pet(index);
    }

    public int selected() {
        return selected;
    }

    public void select(int index) {
        selected = Math.max(0, index);
        run("window.RustPet&&window.RustPet.select(" + selected + ")");
    }

    public void setFocus(boolean on) {
        focus = on;
        run("window.RustPet&&window.RustPet.setFocus(" + on + ")");
    }

    public boolean isFocus() {
        return focus;
    }

    /** 사용자가 말할 때만 로봇들이 잠깐 카메라 쪽을 쳐다본다. */
    public void setListening(boolean on) {
        listening = on;
        run("window.RustPet&&window.RustPet.setListening(" + on + ")");
    }

    public boolean isListening() {
        return listening;
    }

    /** 말을 건 직후 로봇들이 잠깐 이쪽을 본다. */
    public void glance() {
        run("window.RustPet&&window.RustPet.glance()");
    }

    /** 자산 패널(마을 12마리의 보유 금액·집 단계·장비·전적)을 3D 화면 안에 띄운다. */
    public void setHud(boolean on) {
        hud = on;
        run("window.RustPet&&window.RustPet.setHud(" + on + ")");
    }

    public boolean isHud() {
        return hud;
    }

    public void setSound(boolean on) {
        run("window.RustPet&&window.RustPet.setSound(" + on + ")");
    }

    public void pauseWeb() {
        ui.post(new Runnable() {
            @Override
            public void run() {
                if (!destroyed) web.onPause();
            }
        });
    }

    public void resumeWeb() {
        ui.post(new Runnable() {
            @Override
            public void run() {
                if (!destroyed) {
                    web.onResume();
                    // 화면 복귀 시 최신 스냅샷을 다시 밀어 준다(놓친 프레임 보정).
                    if (ready && lastJson != null) push(lastJson, false);
                }
            }
        });
    }

    public void destroy() {
        destroyed = true;
        ui.post(new Runnable() {
            @Override
            public void run() {
                try {
                    removeView(web);
                    web.removeJavascriptInterface("PetBridge");
                    web.destroy();
                } catch (RuntimeException ignored) {
                }
            }
        });
    }

    /** JS → 안드로이드. JavaScriptInterface 메서드는 백그라운드 스레드에서 불린다. */
    private final class Bridge {
        @JavascriptInterface
        public void onReady() {
            Log.i(TAG, "3D 화면 준비 완료");
        }

        @JavascriptInterface
        public void onPetTap(int index) {
            ui.post(new Runnable() {
                @Override
                public void run() {
                    selected = index;
                    if (tapListener != null) tapListener.onPetTap(index);
                }
            });
        }

        /** 집 안 보기를 열었다 — 그 집 주인을 집으로 부른다. */
        @JavascriptInterface
        public void visitHouse(final int index) {
            ui.post(new Runnable() {
                @Override
                public void run() {
                    selected = index;
                    if (visitListener != null) visitListener.onVisit(index);
                }
            });
        }

        /** 화면 안 [⛶] 버튼 — 전체 화면을 켜고 끈다. */
        @JavascriptInterface
        public void toggleFullscreen() {
            ui.post(new Runnable() {
                @Override
                public void run() {
                    if (fullscreenListener != null) fullscreenListener.onToggle();
                }
            });
        }

        /** 하단 바 입력창 — 말을 보낸다. */
        @JavascriptInterface
        public void say(final String text) {
            ui.post(new Runnable() {
                @Override
                public void run() {
                    if (sayListener != null) sayListener.onSay(text);
                }
            });
        }

        /** [가르치기] */
        @JavascriptInterface
        public void teach() {
            ui.post(new Runnable() {
                @Override
                public void run() {
                    if (teachListener != null) teachListener.onTeach();
                }
            });
        }

        /** [말하기] */
        @JavascriptInterface
        public void mic() {
            ui.post(new Runnable() {
                @Override
                public void run() {
                    if (micListener != null) micListener.onMic();
                }
            });
        }

        /** 상단 칩 — 24시간 토글 */
        @JavascriptInterface
        public void toggle24h() {
            ui.post(new Runnable() {
                @Override
                public void run() {
                    if (serviceListener != null) serviceListener.onToggleService();
                }
            });
        }

        /** 관찰자 모드 — 시스템 바 숨김/복원 */
        @JavascriptInterface
        public void observer(final boolean on) {
            ui.post(new Runnable() {
                @Override
                public void run() {
                    if (observerListener != null) observerListener.onObserver(on);
                }
            });
        }

        /** 닫을 화면이 없을 때 — 앱을 끝낸다. */
        @JavascriptInterface
        public void exitApp() {
            ui.post(new Runnable() {
                @Override
                public void run() {
                    if (exitListener != null) exitListener.onExit();
                    else if (getContext() instanceof android.app.Activity) {
                        ((android.app.Activity) getContext()).finish();
                    }
                }
            });
        }

        /** 화면이 마을을 짓기 전에 한 번 부른다 — 배치·LED 프레임은 모두 러스트가 정한다. */
        @JavascriptInterface
        public String scene() {
            try {
                return NativePet.isLoaded() ? NativePet.nativeScene() : "{\"ok\":false}";
            } catch (Throwable t) {
                return "{\"ok\":false}";
            }
        }

        @JavascriptInterface
        public void onLog(String message) {
            Log.i(TAG, String.valueOf(message));
        }
    }
}
