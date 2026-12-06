package com.hsh88888.rustpet;

import android.Manifest;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.speech.RecognitionListener;
import android.speech.RecognizerIntent;
import android.speech.SpeechRecognizer;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.GridLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * 펫 화면 — 3D 마을이 화면 100%를 차지한다.
 *
 * <p>아래쪽 반화면 컨트롤 패널은 없앴다. 화면 위 UI(상단 칩·아이콘·하단 슬림 바·관찰자 모드)는
 * 3D 화면(assets/pet3d.js)이 직접 그리고, 이 액티비티는 그 요청을 받아 처리한다 —
 * 말하기(음성 인식), 가르치기(감정 고르기), 24시간 백그라운드, 시스템 바 숨김.</p>
 */
public class MainActivity extends android.app.Activity implements RecognitionListener {
    private static final int REQ_AUDIO = 401;
    private static final int REQ_NOTIFY = 402;
    private static final long TICK_MS = 500L;

    private long handle;
    private Pet3DView petView;
    private FrameLayout root;

    private final List<PetState> states = new ArrayList<>();
    private WorldSnapshot world;
    private String lastText = null;
    private String lastSay = "";
    private SpeechRecognizer recognizer;
    private boolean listening = false;
    private long lastPartialAt = 0L;
    private int pad;
    private boolean immersive = true;

    private static final String PREFS = "rust_pet_world";
    private static final String KEY_LAST_TICK = "last_tick_wall";

    private final Handler ticker = new Handler(Looper.getMainLooper());
    private long lastTickAt = 0L;
    private final Runnable tickTask = new Runnable() {
        @Override
        public void run() {
            tickWorld();
            ticker.postDelayed(this, TICK_MS);
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        pad = dp(12);
        setContentView(buildUi());
        applyImmersive(true);
        applyInsets();

        if (!NativePet.load()) {
            petView.toast("엔진을 불러오지 못했어요: " + NativePet.loadError());
            return;
        }
        handle = NativePet.nativeOpen(getFilesDir().getAbsolutePath());
        if (handle == 0) {
            petView.toast("펫을 열지 못했어요.");
            return;
        }
        loadStates();
        String firstJson = NativePet.nativeWorld(handle);
        world = WorldSnapshot.parse(firstJson);
        petView.setWorld(firstJson, world, false);
        petView.setServiceOn(PetWorldService.isEnabled(this));
    }

    // ------------------------------------------------------------ 화면 구성

    private int dp(int v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    /** 3D 뷰 하나가 화면 전체 — UI 는 그 안(HTML)에서 그린다. */
    private View buildUi() {
        root = new FrameLayout(this);
        root.setBackgroundColor(0xFF0E1018);

        petView = new Pet3DView(this);
        petView.setOnPetTap(index -> {
            if (handle != 0) {
                String json = NativePet.nativeWorldSelect(handle, index);
                world = WorldSnapshot.parse(json);
                petView.setWorld(json, world, true);
            }
        });
        petView.setOnVisit(index -> {
            if (handle != 0) {
                String json = NativePet.nativeWorldVisit(handle, index);
                world = WorldSnapshot.parse(json);
                petView.setWorld(json, world, true);
            }
        });
        petView.setOnSay(text -> react(text));
        petView.setOnTeach(() -> showTeachDialog());
        petView.setOnMic(this::startListening);
        petView.setOnToggleService(this::toggleBackground);
        // 관찰자 모드에서도 시스템 바는 이미 숨겨져 있다 — 다시 보이지 않게 유지한다.
        petView.setOnObserver(on -> applyImmersive(true));
        petView.setOnBack(this::onBackPressed);
        petView.setOnExit(this::finish);
        root.addView(petView, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        return root;
    }

    private void applyInsets() {
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            int top = 0;
            int bottom = 0;
            if (Build.VERSION.SDK_INT >= 30) {
                android.graphics.Insets bars = insets.getInsets(WindowInsets.Type.systemBars());
                top = immersive ? 0 : bars.top;
                bottom = immersive ? 0 : bars.bottom;
            } else if (!immersive) {
                top = insets.getSystemWindowInsetTop();
                bottom = insets.getSystemWindowInsetBottom();
            }
            v.setPadding(0, top, 0, bottom);
            return insets;
        });
        root.requestApplyInsets();
    }

    /** 시스템 바까지 숨기는 진짜 전체 화면(관찰자 모드에서도 쓴다). */
    private void applyImmersive(boolean on) {
        immersive = on;
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController c = getWindow().getInsetsController();
            if (c != null) {
                if (on) {
                    c.hide(WindowInsets.Type.systemBars());
                    c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                } else {
                    c.show(WindowInsets.Type.systemBars());
                }
            }
        } else {
            getWindow().getDecorView().setSystemUiVisibility(on
                    ? (View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_LAYOUT_STABLE)
                    : View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR);
        }
        applyInsets();
    }

    @Override
    public void onBackPressed() {
        // 관찰자 모드면 먼저 UI 를 되살린다.
        petView.back();
    }

    private void loadStates() {
        states.clear();
        try {
            for (Object o : PetState.parseList(NativePet.nativeStates())) {
                states.add(PetState.parse(o));
            }
        } catch (RuntimeException e) {
            petView.toast("상태 목록을 읽지 못했어요");
        }
    }

    // ------------------------------------------------------------ 월드

    private void tickWorld() {
        if (handle == 0) return;
        long now = System.currentTimeMillis();
        float dt = lastTickAt == 0 ? TICK_MS / 1000f : Math.min(30f, (now - lastTickAt) / 1000f);
        lastTickAt = now;
        try {
            String json = NativePet.nativeWorldTick(handle, dt);
            world = WorldSnapshot.parse(json);
            rememberTick(now);
            petView.setWorld(json, world, true);
            if (world != null) {
                petView.setChrome(world.summary);
            }
        } catch (RuntimeException e) {
            petView.toast("생활 틱 오류: " + e.getMessage());
        }
    }

    private void rememberTick(long wallMillis) {
        getSharedPreferences(PREFS, MODE_PRIVATE).edit().putLong(KEY_LAST_TICK, wallMillis).apply();
    }

    /** 로봇들에게 말을 건다 — 12마리가 각자 성격대로 반응한다. */
    private void react(String text) {
        if (handle == 0 || text == null) return;
        String trimmed = text.trim();
        if (trimmed.isEmpty()) return;
        lastText = trimmed;
        try {
            String json = NativePet.nativeWorldSay(handle, trimmed);
            world = WorldSnapshot.parse(json);
            if (world != null && !world.ok) {
                petView.toast("반응을 읽지 못했어요: " + world.error);
                return;
            }
            petView.setWorld(json, world, true);
            petView.glance();
            WorldPet p = petView.pet(petView.selected());
            if (p != null) {
                lastSay = "“" + trimmed + "” → " + p.name + "는 " + p.state.name;
                petView.setChrome(lastSay);
            }
        } catch (RuntimeException e) {
            petView.toast("반응 중 오류: " + e.getMessage());
        }
    }

    // ------------------------------------------------------------ 가르치기

    private void showTeachDialog() {
        if (states.isEmpty()) {
            petView.toast("상태 목록이 아직 없어요.");
            return;
        }
        if (lastText == null) {
            petView.toast("먼저 로봇에게 말을 걸어 주세요.");
            return;
        }
        final int[] picked = {11 * 4 + 1}; // 평온·조금
        final boolean[] all = {false};

        ScrollView scroll = new ScrollView(this);
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(16), dp(8), dp(16), dp(6));

        TextView guide = new TextView(this);
        guide.setText("이 말에 어울리는 감정과 강도를 골라 주세요.\n\"" + lastText + "\"");
        guide.setTextSize(12.5f);
        guide.setTextColor(0xFF5A5266);
        box.addView(guide);

        LinearLayout targetRow = new LinearLayout(this);
        targetRow.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams trp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        trp.topMargin = dp(8);
        box.addView(targetRow, trp);

        WorldPet sel = petView.pet(petView.selected());
        String selName = sel == null ? "선택한 로봇" : sel.name;
        Button toOne = new Button(this);
        toOne.setText(selName + "에게");
        toOne.setAllCaps(false);
        toOne.setTextSize(11.5f);
        Button toAll = new Button(this);
        toAll.setText("모두에게");
        toAll.setAllCaps(false);
        toAll.setTextSize(11.5f);
        targetRow.addView(toOne, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        targetRow.addView(toAll, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        TextView preview = new TextView(this);
        preview.setTextSize(13f);
        preview.setTextColor(0xFF2E2634);
        preview.setGravity(Gravity.CENTER);
        preview.setPadding(0, dp(6), 0, dp(2));
        box.addView(preview);

        PetView mini = new PetView(this);
        LinearLayout.LayoutParams miniLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(132));
        box.addView(mini, miniLp);

        TextView emotionLabel = new TextView(this);
        emotionLabel.setText("감정 (30)");
        emotionLabel.setTextSize(11.5f);
        emotionLabel.setTextColor(0xFF8C8496);
        LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        llp.topMargin = dp(6);
        box.addView(emotionLabel, llp);

        GridLayout grid = new GridLayout(this);
        grid.setColumnCount(3);
        box.addView(grid);

        List<Button> chips = new ArrayList<>();
        List<Button> intensities = new ArrayList<>();

        Runnable refresh = () -> {
            int id = Math.max(0, Math.min(states.size() - 1, picked[0]));
            PetState s = states.get(id);
            preview.setText(s.name + "  (id " + s.id + ")");
            mini.setSingleState(s);
            for (int i = 0; i < chips.size(); i++) {
                Button b = chips.get(i);
                boolean on = i == picked[0] / 4;
                b.setBackgroundColor(on ? 0xFFFFE3A6 : 0x00000000);
                b.setTextColor(on ? 0xFF6B4B00 : 0xFF3A3040);
            }
            for (int i = 0; i < intensities.size(); i++) {
                Button b = intensities.get(i);
                boolean on = i == picked[0] % 4;
                b.setBackgroundColor(on ? 0xFFFFD9E2 : 0x00000000);
                b.setTextColor(on ? 0xFF7A2E44 : 0xFF3A3040);
            }
        };

        for (int e = 0; e < 30 && e * 4 < states.size(); e++) {
            final int emotion = e;
            Button b = new Button(this);
            b.setText(states.get(e * 4).emotion);
            b.setAllCaps(false);
            b.setTextSize(11f);
            b.setPadding(0, 0, 0, 0);
            b.setMinHeight(dp(40));
            b.setMinWidth(0);
            GridLayout.LayoutParams gp = new GridLayout.LayoutParams();
            gp.width = 0;
            gp.columnSpec = GridLayout.spec(e % 3, 1, 1f);
            gp.setMargins(dp(2), dp(1), dp(2), dp(1));
            grid.addView(b, gp);
            b.setOnClickListener(v -> {
                picked[0] = emotion * 4 + (picked[0] % 4);
                refresh.run();
            });
            chips.add(b);
        }

        TextView intensityLabel = new TextView(this);
        intensityLabel.setText("강도");
        intensityLabel.setTextSize(11.5f);
        intensityLabel.setTextColor(0xFF8C8496);
        LinearLayout.LayoutParams ilp2 = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        ilp2.topMargin = dp(6);
        box.addView(intensityLabel, ilp2);

        LinearLayout intensityRow = new LinearLayout(this);
        intensityRow.setOrientation(LinearLayout.HORIZONTAL);
        box.addView(intensityRow);
        for (int v = 0; v < 4 && v < states.size(); v++) {
            final int level = v;
            Button b = new Button(this);
            b.setText(states.get(v).variant);
            b.setAllCaps(false);
            b.setTextSize(12f);
            intensityRow.addView(b, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
            b.setOnClickListener(vw -> {
                picked[0] = (picked[0] / 4) * 4 + level;
                refresh.run();
            });
            intensities.add(b);
        }

        scroll.addView(box);

        AlertDialog dialog = new AlertDialog.Builder(this)
                .setTitle("다른 반응 가르치기")
                .setView(scroll)
                .setPositiveButton("가르치기", null)
                .setNegativeButton("취소", null)
                .create();
        dialog.setOnShowListener(d -> {
            toOne.setBackgroundColor(0xFFFFE3A6);
            toOne.setOnClickListener(v -> {
                all[0] = false;
                toOne.setBackgroundColor(0xFFFFE3A6);
                toAll.setBackgroundColor(0x00000000);
            });
            toAll.setOnClickListener(v -> {
                all[0] = true;
                toAll.setBackgroundColor(0xFFFFE3A6);
                toOne.setBackgroundColor(0x00000000);
            });
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
                int id = Math.max(0, Math.min(states.size() - 1, picked[0]));
                int target = all[0] ? -1 : petView.selected();
                String json = NativePet.nativeWorldTeach(handle, lastText, target, id);
                world = WorldSnapshot.parse(json);
                petView.setWorld(json, world, true);
                WorldPet p = petView.pet(all[0] ? 0 : target);
                lastSay = "가르쳤어요: \"" + lastText + "\" → " + states.get(id).name
                        + (all[0] ? " (모두에게)" : " (" + (p == null ? "" : p.name) + "에게)");
                petView.setChrome(lastSay);
                petView.toast(lastSay);
                dialog.dismiss();
            });
        });
        dialog.show();
        refresh.run();
        mini.setSingleState(states.get(picked[0]));
    }

    // ------------------------------------------------------------ 24시간 백그라운드

    private void toggleBackground() {
        boolean on = !PetWorldService.isEnabled(this);
        setBackground(on);
        petView.setServiceOn(on);
    }

    private void setBackground(boolean on) {
        if (on) {
            if (Build.VERSION.SDK_INT >= 33
                    && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, REQ_NOTIFY);
            }
            PetWorldService.setEnabled(this, true);
            startWorldService(PetWorldService.ACTION_START);
            petView.toast("24시간 생활을 켰어요. 알림에서도 볼 수 있어요.");
        } else {
            PetWorldService.setEnabled(this, false);
            stopService(new Intent(this, PetWorldService.class));
            petView.toast("24시간 생활을 껐어요.");
        }
    }

    private void startWorldService(String action) {
        Intent i = new Intent(this, PetWorldService.class);
        i.setAction(action);
        try {
            if (action.equals(PetWorldService.ACTION_START)) {
                startForegroundService(i);
            } else {
                startService(i);
            }
        } catch (RuntimeException e) {
            petView.toast("백그라운드 시작 실패: " + e.getMessage());
        }
    }

    // ------------------------------------------------------------ 음성 귀

    private void startListening() {
        if (listening) {
            stopListening();
            return;
        }
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, REQ_AUDIO);
            return;
        }
        if (!SpeechRecognizer.isRecognitionAvailable(this)) {
            petView.toast("이 기기에서는 음성 인식을 쓸 수 없어요. 텍스트로 말해 주세요.");
            return;
        }
        if (recognizer == null) {
            recognizer = SpeechRecognizer.createSpeechRecognizer(this);
            recognizer.setRecognitionListener(this);
        }
        Intent intent = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
        intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
        intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE, "ko-KR");
        intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_PREFERENCE, "ko-KR");
        intent.putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true);
        intent.putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 3);
        intent.putExtra(RecognizerIntent.EXTRA_CALLING_PACKAGE, getPackageName());
        try {
            recognizer.startListening(intent);
            listening = true;
            petView.setListening(true);
            petView.setMicState(true);
            petView.toast("듣고 있어요. 편하게 말해 주세요.");
        } catch (RuntimeException e) {
            listening = false;
            petView.setListening(false);
            petView.toast("음성 인식을 시작하지 못했어요: " + e.getMessage());
        }
    }

    private void stopListening() {
        if (recognizer != null) {
            try {
                recognizer.stopListening();
            } catch (RuntimeException ignored) {
            }
        }
        finishListening();
    }

    private void finishListening() {
        listening = false;
        petView.setListening(false);
        petView.setMicState(false);
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode == REQ_AUDIO) {
            if (grantResults.length > 0 && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
                startListening();
            } else {
                petView.toast("마이크 권한이 없어 음성으로는 들을 수 없어요.");
            }
        } else if (requestCode == REQ_NOTIFY) {
            if (grantResults.length > 0 && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
                petView.toast("알림 권한을 받았어요.");
            }
        }
    }

    @Override
    public void onReadyForSpeech(Bundle params) {
        petView.toast("듣고 있어요…");
    }

    @Override
    public void onBeginningOfSpeech() {
    }

    @Override
    public void onRmsChanged(float rmsdB) {
    }

    @Override
    public void onBufferReceived(byte[] buffer) {
    }

    @Override
    public void onEndOfSpeech() {
        finishListening();
    }

    @Override
    public void onError(int error) {
        finishListening();
        petView.toast(speechError(error));
    }

    @Override
    public void onResults(Bundle results) {
        finishListening();
        String text = best(results);
        if (text == null || text.trim().isEmpty()) {
            petView.toast("잘 못 들었어요. 다시 말해 주세요.");
            return;
        }
        // 화면 쪽 입력창에도 채우고 바로 반응한다.
        petView.heardText(text);
        react(text);
    }

    @Override
    public void onPartialResults(Bundle partialResults) {
        String text = best(partialResults);
        if (text == null || text.trim().isEmpty()) return;
        long now = System.currentTimeMillis();
        if (now - lastPartialAt < 380) return;
        lastPartialAt = now;
        petView.partialText(text);
    }

    @Override
    public void onEvent(int eventType, Bundle params) {
    }

    private String best(Bundle bundle) {
        if (bundle == null) return null;
        ArrayList<String> list = bundle.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION);
        if (list == null || list.isEmpty()) return null;
        return list.get(0);
    }

    private String speechError(int error) {
        switch (error) {
            case SpeechRecognizer.ERROR_NO_MATCH:
                return "잘 못 들었어요. 한 번 더 말해 주세요.";
            case SpeechRecognizer.ERROR_SPEECH_TIMEOUT:
                return "아무 말도 들리지 않았어요.";
            case SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS:
                return "마이크 권한이 없어요.";
            case SpeechRecognizer.ERROR_RECOGNIZER_BUSY:
                return "음성 인식이 바빠요. 잠시 뒤 다시 눌러 주세요.";
            case SpeechRecognizer.ERROR_NETWORK:
            case SpeechRecognizer.ERROR_NETWORK_TIMEOUT:
                return "음성 인식 서버에 연결하지 못했어요. 텍스트로 말해 주세요.";
            default:
                return "음성 인식 오류(" + error + "). 텍스트로 말해 주세요.";
        }
    }

    // ------------------------------------------------------------ 생명주기

    @Override
    protected void onResume() {
        super.onResume();
        // 앱이 보이는 동안은 앱이 직접 생활을 굴린다(서비스 틱은 잠시 멈춤).
        petView.setServiceOn(PetWorldService.isEnabled(this));
        if (PetWorldService.isEnabled(this)) startWorldService(PetWorldService.ACTION_PAUSE);
        if (handle != 0) {
            long last = getSharedPreferences(PREFS, MODE_PRIVATE).getLong(KEY_LAST_TICK, 0L);
            long gap = last == 0L ? 0L : (System.currentTimeMillis() - last) / 1000L;
            String json;
            if (gap >= 10L) {
                // 앱을 나가 있던 동안의 생활을 한 번에 보정한다.
                json = NativePet.nativeWorldTick(handle, Math.min((float) gap, 86_400f));
            } else {
                json = NativePet.nativeWorld(handle);
            }
            world = WorldSnapshot.parse(json);
            rememberTick(System.currentTimeMillis());
            petView.setWorld(json, world, true);
        }
        lastTickAt = 0L;
        ticker.removeCallbacks(tickTask);
        ticker.postDelayed(tickTask, TICK_MS);
    }

    @Override
    protected void onPause() {
        ticker.removeCallbacks(tickTask);
        if (listening) stopListening();
        if (handle != 0) NativePet.nativeWorldSave(handle);
        if (PetWorldService.isEnabled(this)) startWorldService(PetWorldService.ACTION_RESUME);
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        ticker.removeCallbacks(tickTask);
        if (recognizer != null) {
            try {
                recognizer.destroy();
            } catch (RuntimeException ignored) {
            }
            recognizer = null;
        }
        petView.destroy();
        if (handle != 0) {
            NativePet.nativeClose(handle);
            handle = 0;
        }
        super.onDestroy();
    }
}
