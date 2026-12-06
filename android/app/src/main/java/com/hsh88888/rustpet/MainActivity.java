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
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.widget.Button;
import android.widget.EditText;
import android.widget.GridLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * 펫 화면 — 3D 마을(로봇 12마리·보금자리 10채·공원·놀이터·트랙·상점), 한국어 귀(음성+텍스트),
 * 30감정×4강도 가르치기, 24시간 백그라운드 생활까지.
 */
public class MainActivity extends android.app.Activity implements RecognitionListener {
    private static final int REQ_AUDIO = 401;
    private static final int REQ_NOTIFY = 402;
    private static final int BG = 0xFFFFF8F0;
    private static final long TICK_MS = 500L;

    private long handle;
    private Pet3DView petView;
    private TextView titleText;
    private TextView engineText;
    private TextView infoText;
    private TextView logText;
    private TextView statusText;
    private EditText input;
    private Button micButton;
    /** 마을만 보이는 전체 화면 */
    private LinearLayout rootView;
    private boolean fullscreen = false;
    private Button focusButton;
    private Button assetButton;
    private TextView walletText;
    private Switch backgroundSwitch;

    private final List<PetState> states = new ArrayList<>();
    private WorldSnapshot world;
    private String lastText = null;
    private SpeechRecognizer recognizer;
    private boolean listening = false;
    private long lastPartialAt = 0L;
    private int pad;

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
        pad = dp(16);
        getWindow().setStatusBarColor(BG);
        getWindow().setNavigationBarColor(BG);
        getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR);
        setContentView(buildUi());

        if (!NativePet.load()) {
            status("엔진을 불러오지 못했어요: " + NativePet.loadError());
            micButton.setEnabled(false);
            return;
        }
        handle = NativePet.nativeOpen(getFilesDir().getAbsolutePath());
        if (handle == 0) {
            status("펫을 열지 못했어요.");
            return;
        }
        loadStates();
        String firstJson = NativePet.nativeWorld(handle);
        world = WorldSnapshot.parse(firstJson);
        petView.setWorld(firstJson, world, false);
        updateInfo();
        status("로봇을 콕 누르면 살림을 보여 줘요. [자산]을 누르면 12마리 자산표가 열려요.");
        backgroundSwitch.setChecked(PetWorldService.isEnabled(this));
    }

    // ------------------------------------------------------------ 화면 구성

    private int dp(int v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    private View buildUi() {
        LinearLayout root = new LinearLayout(this);
        rootView = root;
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(BG);
        root.setPadding(pad, pad, pad, pad);
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            int top;
            int bottom;
            if (Build.VERSION.SDK_INT >= 30) {
                android.graphics.Insets bars = insets.getInsets(
                        WindowInsets.Type.systemBars() | WindowInsets.Type.ime());
                top = bars.top;
                bottom = bars.bottom;
            } else {
                top = insets.getSystemWindowInsetTop();
                bottom = insets.getSystemWindowInsetBottom();
            }
            if (fullscreen) {
                v.setPadding(0, 0, 0, 0);
            } else {
                v.setPadding(pad, pad + top, pad, pad + bottom);
            }
            return insets;
        });

        LinearLayout header = new LinearLayout(this);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);

        LinearLayout titles = new LinearLayout(this);
        titles.setOrientation(LinearLayout.VERTICAL);
        titleText = new TextView(this);
        titleText.setText("🤖 러스트 펫 Claude");
        titleText.setTextSize(20f);
        titleText.setTextColor(0xFF2E2634);
        titleText.setTypeface(android.graphics.Typeface.DEFAULT_BOLD);
        engineText = new TextView(this);
        engineText.setTextSize(10.5f);
        engineText.setTextColor(0xFF8C8496);
        engineText.setText("30감정 × 4강도 · 12마리 · v" + BuildConfig.VERSION_NAME);
        titles.addView(titleText);
        titles.addView(engineText);
        header.addView(titles, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        assetButton = new Button(this);
        assetButton.setText("자산");
        assetButton.setAllCaps(false);
        assetButton.setTextSize(11f);
        assetButton.setOnClickListener(v -> toggleAsset());
        header.addView(assetButton);

        focusButton = new Button(this);
        focusButton.setText("집중");
        focusButton.setAllCaps(false);
        focusButton.setTextSize(11f);
        focusButton.setOnClickListener(v -> toggleFocus());
        header.addView(focusButton);
        root.addView(header);

        petView = new Pet3DView(this);
        petView.setOnPetTap(index -> {
            if (handle != 0) {
                String json = NativePet.nativeWorldSelect(handle, index);
                world = WorldSnapshot.parse(json);
                petView.setWorld(json, world, true);
            }
            updateInfo();
        });
        petView.setOnFullscreen(this::toggleFullscreen);
        petView.setOnVisit(index -> {
            if (handle != 0) {
                String json = NativePet.nativeWorldVisit(handle, index);
                world = WorldSnapshot.parse(json);
                petView.setWorld(json, world, true);
            }
            updateInfo();
        });
        LinearLayout.LayoutParams petLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f);
        petLp.topMargin = dp(6);
        petLp.bottomMargin = dp(4);
        root.addView(petView, petLp);

        infoText = new TextView(this);
        infoText.setTextSize(15f);
        infoText.setTextColor(0xFF2E2634);
        infoText.setGravity(Gravity.CENTER);
        infoText.setTypeface(android.graphics.Typeface.DEFAULT_BOLD);
        infoText.setText("…");
        LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        ilp.topMargin = dp(8);
        root.addView(infoText, ilp);

        walletText = new TextView(this);
        walletText.setTextSize(12.5f);
        walletText.setTextColor(0xFF1D5C3A);
        walletText.setGravity(Gravity.CENTER);
        walletText.setText("💰 …");
        LinearLayout.LayoutParams wlp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        wlp.topMargin = dp(2);
        root.addView(walletText, wlp);

        logText = new TextView(this);
        logText.setTextSize(11f);
        logText.setTextColor(0xFF8C8496);
        logText.setGravity(Gravity.CENTER);
        logText.setText(" ");
        root.addView(logText);

        LinearLayout teachRow = new LinearLayout(this);
        teachRow.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams trlp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        trlp.topMargin = dp(6);
        root.addView(teachRow, trlp);

        Button teachButton = new Button(this);
        teachButton.setText("다른 반응 가르치기");
        teachButton.setAllCaps(false);
        teachButton.setTextSize(11.5f);
        teachButton.setOnClickListener(v -> showTeachDialog());
        teachRow.addView(teachButton, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1.5f));

        Button praiseButton = new Button(this);
        praiseButton.setText("칭찬");
        praiseButton.setAllCaps(false);
        praiseButton.setTextSize(11.5f);
        praiseButton.setOnClickListener(v -> praise());
        teachRow.addView(praiseButton, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 0.6f));

        Button resetButton = new Button(this);
        resetButton.setText("초기화");
        resetButton.setAllCaps(false);
        resetButton.setTextSize(11.5f);
        resetButton.setOnClickListener(v -> confirmReset());
        teachRow.addView(resetButton, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 0.7f));

        LinearLayout inputRow = new LinearLayout(this);
        inputRow.setOrientation(LinearLayout.HORIZONTAL);
        inputRow.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams irlp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        irlp.topMargin = dp(4);
        root.addView(inputRow, irlp);

        input = new EditText(this);
        input.setHint("로봇들에게 말해 보세요");
        input.setTextSize(15f);
        input.setSingleLine(true);
        input.setInputType(InputType.TYPE_CLASS_TEXT);
        inputRow.addView(input, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        Button send = new Button(this);
        send.setText("보내기");
        send.setAllCaps(false);
        send.setTextSize(12f);
        send.setOnClickListener(v -> sendText());
        inputRow.addView(send);

        micButton = new Button(this);
        micButton.setText("🎤  말하기");
        micButton.setAllCaps(false);
        micButton.setTextSize(17f);
        LinearLayout.LayoutParams mlp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(54));
        mlp.topMargin = dp(4);
        root.addView(micButton, mlp);
        micButton.setOnClickListener(v -> startListening());

        LinearLayout bgRow = new LinearLayout(this);
        bgRow.setOrientation(LinearLayout.HORIZONTAL);
        bgRow.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams brlp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        brlp.topMargin = dp(2);
        root.addView(bgRow, brlp);

        backgroundSwitch = new Switch(this);
        backgroundSwitch.setText("24시간 백그라운드");
        backgroundSwitch.setTextSize(12f);
        backgroundSwitch.setOnCheckedChangeListener((b, checked) -> setBackground(checked));
        bgRow.addView(backgroundSwitch, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        statusText = new TextView(this);
        statusText.setTextSize(10.5f);
        statusText.setTextColor(0xFF8C8496);
        statusText.setText(" ");
        bgRow.addView(statusText);

        return root;
    }

    private void loadStates() {
        states.clear();
        try {
            for (Object o : PetState.parseList(NativePet.nativeStates())) {
                states.add(PetState.parse(o));
            }
            Object v = MiniJson.parse(NativePet.nativeVersion());
            int count = MiniJson.i(MiniJson.asObject(v).get("states"), states.size());
            int params = MiniJson.i(MiniJson.asObject(v).get("params"), 0);
            engineText.setText(String.format(Locale.KOREA,
                    "30감정 × 4강도 · %d상태 · 12마리 · v%s", count, BuildConfig.VERSION_NAME));
        } catch (RuntimeException e) {
            engineText.setText("상태 목록을 읽지 못했어요");
        }
    }

    /** 3D 화면 안의 자산 패널(12마리 보유 금액·집 단계·장비·전적)을 여닫는다. */
    private void toggleAsset() {
        boolean next = !petView.isHud();
        petView.setHud(next);
        assetButton.setText(next ? "자산 닫기" : "자산");
        status(next ? "자산 패널을 열었어요 — 로봇 12마리의 살림을 한눈에." : "자산 패널을 닫았어요.");
        if (world != null) {
            logText.setText(world.economyLine());
        }
    }

    /** 전체 화면 — 3D 마을 말고는 모두 숨기고 상태 표시줄·내비게이션 바도 감춘다. */
    private void toggleFullscreen() {
        setFullscreen(!fullscreen);
    }

    private void setFullscreen(boolean on) {
        fullscreen = on;
        for (int i = 0; i < rootView.getChildCount(); i++) {
            View child = rootView.getChildAt(i);
            if (child != petView) child.setVisibility(on ? View.GONE : View.VISIBLE);
        }
        LinearLayout.LayoutParams lp = (LinearLayout.LayoutParams) petView.getLayoutParams();
        lp.topMargin = on ? 0 : dp(6);
        lp.bottomMargin = on ? 0 : dp(4);
        petView.setLayoutParams(lp);
        petView.setRounded(!on);
        if (Build.VERSION.SDK_INT >= 30) {
            android.view.WindowInsetsController c = getWindow().getInsetsController();
            if (c != null) {
                if (on) {
                    c.hide(WindowInsets.Type.systemBars());
                    c.setSystemBarsBehavior(android.view.WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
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
        rootView.requestApplyInsets();
        petView.setFullscreen(on);
    }

    @Override
    public void onBackPressed() {
        if (fullscreen) {
            setFullscreen(false);
            return;
        }
        super.onBackPressed();
    }

    private void toggleFocus() {
        boolean next = !petView.isFocus();
        petView.setFocus(next);
        focusButton.setText(next ? "월드" : "집중");
        updateInfo();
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
            if (world != null && world.race != null && !world.race.phase.isEmpty()) {
                logText.setText(world.race.line());
            } else if (!lastSay.isEmpty()) {
                logText.setText(lastSay);
            } else if (world != null && !world.lastLog().isEmpty()) {
                logText.setText(world.lastLog());
            }
        } catch (RuntimeException e) {
            status("생활 틱 오류: " + e.getMessage());
        }
    }

    private String lastSay = "";

    private void rememberTick(long wallMillis) {
        getSharedPreferences(PREFS, MODE_PRIVATE).edit().putLong(KEY_LAST_TICK, wallMillis).apply();
    }

    private void updateInfo() {
        WorldPet p = petView.pet(petView.selected());
        if (p != null) {
            String where = p.atHome ? " · 🏡 보금자리에서 쉬는 중" : "";
            String badge = p.roleLabel().isEmpty() ? "" : p.roleLabel() + " ";
            infoText.setText(badge + p.name + " · " + p.personality + " · " + p.state.name + where);
            walletText.setText(p.walletLine());
            String line = p.hint == null || p.hint.isEmpty() ? "" : p.hint;
            if (world != null && !world.summary.isEmpty()) {
                line = line.isEmpty() ? world.summary : line + "   |   " + world.summary;
            }
            logText.setText(line);
            if (world != null) {
                Talk talk = world.talkOf(p.id);
                if (talk != null) {
                    logText.setText(talk.line());
                }
            }
        }
    }

    private void sendText() {
        String text = input.getText().toString().trim();
        if (text.isEmpty()) {
            status("할 말을 적어 주세요.");
            return;
        }
        react(text);
    }

    private void react(String text) {
        if (handle == 0 || text == null) return;
        String trimmed = text.trim();
        if (trimmed.isEmpty()) return;
        lastText = trimmed;
        try {
            String json = NativePet.nativeWorldSay(handle, trimmed);
            world = WorldSnapshot.parse(json);
            if (world != null && !world.ok) {
                status("반응을 읽지 못했어요: " + world.error);
                return;
            }
            petView.setWorld(json, world, true);
            petView.glance();
            WorldPet p = petView.pet(petView.selected());
            if (p != null) {
                lastSay = "“" + trimmed + "” → " + p.name + "는 " + p.state.name;
                infoText.setText(p.name + " · " + p.personality + " · " + p.state.name
                        + (p.atHome ? " · 🏡 보금자리에서 쉬는 중" : ""));
                logText.setText(lastSay);
            }
            status("12마리가 각자 성격대로 반응했어요.");
        } catch (RuntimeException e) {
            status("반응 중 오류: " + e.getMessage());
        }
    }

    private void praise() {
        if (lastText == null || handle == 0) {
            status("먼저 펫에게 말을 걸어 주세요.");
            return;
        }
        try {
            NativePet.nativePraise(handle, lastText);
            react(lastText);
            status("칭찬했어요. 반응이 조금 더 강해졌어요.");
        } catch (RuntimeException e) {
            status("칭찬 중 오류: " + e.getMessage());
        }
    }

    private void confirmReset() {
        new AlertDialog.Builder(this)
                .setTitle("초기화")
                .setMessage("가르친 내용과 마을의 생활 기록(돈·집·전적)을 모두 지우고 처음으로 돌아갈까요?")
                .setPositiveButton("초기화", (d, which) -> {
                    if (handle == 0) return;
                    String json = NativePet.nativeWorldReset(handle);
                    world = WorldSnapshot.parse(json);
                    petView.setWorld(json, world, false);
                    lastSay = "";
                    updateInfo();
                    status("처음 상태로 돌아갔어요.");
                })
                .setNegativeButton("취소", null)
                .show();
    }

    private void status(String text) {
        statusText.setText(text);
    }

    // ------------------------------------------------------------ 가르치기

    private void showTeachDialog() {
        if (states.isEmpty()) {
            status("상태 목록이 아직 없어요.");
            return;
        }
        if (lastText == null) {
            Toast.makeText(this, "먼저 펫에게 말을 걸어 주세요.", Toast.LENGTH_SHORT).show();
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
        String selName = sel == null ? "선택한 펫" : sel.name;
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
                logText.setText(lastSay);
                status(lastSay);
                dialog.dismiss();
            });
        });
        dialog.show();
        refresh.run();
        mini.setSingleState(states.get(picked[0]));
    }

    // ------------------------------------------------------------ 24시간 백그라운드

    private void setBackground(boolean on) {
        if (on) {
            if (Build.VERSION.SDK_INT >= 33
                    && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, REQ_NOTIFY);
            }
            PetWorldService.setEnabled(this, true);
            startWorldService(PetWorldService.ACTION_START);
            status("24시간 생활을 켰어요. 알림에서도 볼 수 있어요.");
        } else {
            PetWorldService.setEnabled(this, false);
            stopService(new Intent(this, PetWorldService.class));
            status("24시간 생활을 껐어요.");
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
            status("백그라운드 시작 실패: " + e.getMessage());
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
            status("이 기기에서는 음성 인식을 쓸 수 없어요. 텍스트로 말해 주세요.");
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
            micButton.setText("🎙  듣는 중… (누르면 멈춤)");
            status("듣고 있어요. 편하게 말해 주세요.");
        } catch (RuntimeException e) {
            listening = false;
            petView.setListening(false);
            status("음성 인식을 시작하지 못했어요: " + e.getMessage());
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
        micButton.setText("🎤  말하기");
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode == REQ_AUDIO) {
            if (grantResults.length > 0 && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
                startListening();
            } else {
                status("마이크 권한이 없어 음성으로는 들을 수 없어요.");
            }
        } else if (requestCode == REQ_NOTIFY) {
            if (grantResults.length > 0 && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
                status("알림 권한을 받았어요.");
            }
        }
    }

    @Override
    public void onReadyForSpeech(Bundle params) {
        status("듣고 있어요…");
    }

    @Override
    public void onBeginningOfSpeech() {
        status("듣는 중…");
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
        status(speechError(error));
    }

    @Override
    public void onResults(Bundle results) {
        finishListening();
        String text = best(results);
        if (text == null || text.trim().isEmpty()) {
            status("잘 못 들었어요. 다시 말해 주세요.");
            return;
        }
        input.setText(text);
        input.setSelection(input.getText().length());
        react(text);
    }

    @Override
    public void onPartialResults(Bundle partialResults) {
        String text = best(partialResults);
        if (text == null || text.trim().isEmpty()) return;
        long now = System.currentTimeMillis();
        if (now - lastPartialAt < 380) return;
        lastPartialAt = now;
        input.setText(text);
        input.setSelection(input.getText().length());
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
        backgroundSwitch.setChecked(PetWorldService.isEnabled(this));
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
            updateInfo();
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
