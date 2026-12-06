package com.hsh88888.rustpet;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** 3D 월드에 사는 로봇 한 마리 — 위치·성향·지금 표정·살림(돈·집·장비·전적). */
public final class WorldPet {
    public int id;
    public String name = "";
    public String personality = "";
    /** villager | referee | merchant */
    public String role = "villager";
    public String key = "";
    public int[] color = {255, 196, 140};
    public int[] accent = {255, 235, 200};
    public float x;
    public float y;
    public float z;
    public float yaw;
    public float energy = 0.5f;
    public float confidence;
    /** 이 로봇의 개인 보금자리(집 앞마당) 좌표와 '집에서 쉬는 중' 여부 */
    public float homeX;
    public float homeZ;
    public boolean atHome;
    /** idle | shop | job */
    public String mode = "idle";
    public String friend = "";
    public float friendAffinity;
    public String hint = "";
    public PetState state = new PetState();

    // ---- 살림 (v1.3.0 경제 순환)
    public long money;
    public long worth;
    /** 1 오두막 … 4 저택 */
    public int house = 1;
    public String houseName = "오두막";
    /** 0 없음 / 1 운동화 / 2 터보칩 / 3 부스터 */
    public int gear;
    public String gearName = "없음";
    public int wins;
    public int races;
    public int jobs;
    /** v1.4.2 — 은행 예금·대출 */
    public long deposit;
    public long loan;

    // 화면 보간용(러스트 좌표로 부드럽게 따라간다)
    public float shownX;
    public float shownZ;
    public float shownYaw;

    public static WorldPet parse(Object root) {
        Map<String, Object> m = MiniJson.asObject(root);
        WorldPet p = new WorldPet();
        p.id = MiniJson.i(m.get("id"), 0);
        p.name = MiniJson.str(m.get("name"), "");
        p.personality = MiniJson.str(m.get("personality"), "");
        p.role = MiniJson.str(m.get("role"), "villager");
        p.key = MiniJson.str(m.get("key"), "");
        p.color = rgb(m.get("color"), p.color);
        p.accent = rgb(m.get("accent"), p.accent);
        p.x = MiniJson.f(m.get("x"), 0f);
        p.y = MiniJson.f(m.get("y"), 0f);
        p.z = MiniJson.f(m.get("z"), 0f);
        p.yaw = MiniJson.f(m.get("yaw"), 0f);
        p.energy = MiniJson.f(m.get("energy"), 0.5f);
        p.homeX = MiniJson.f(m.get("homeX"), 0f);
        p.homeZ = MiniJson.f(m.get("homeZ"), 0f);
        p.atHome = MiniJson.bool(m.get("atHome"), false);
        p.mode = MiniJson.str(m.get("mode"), "idle");
        p.confidence = MiniJson.f(m.get("confidence"), 0f);
        p.friend = MiniJson.str(m.get("friend"), "");
        p.friendAffinity = MiniJson.f(m.get("friendAffinity"), 0f);
        p.hint = MiniJson.str(m.get("hint"), "");
        p.state = PetState.parse(m.get("state"));
        p.money = MiniJson.l(m.get("money"), 0L);
        p.worth = MiniJson.l(m.get("worth"), p.money);
        p.house = MiniJson.i(m.get("house"), 1);
        p.houseName = MiniJson.str(m.get("houseName"), "오두막");
        p.gear = MiniJson.i(m.get("gear"), 0);
        p.gearName = MiniJson.str(m.get("gearName"), "없음");
        p.wins = MiniJson.i(m.get("wins"), 0);
        p.races = MiniJson.i(m.get("races"), 0);
        p.jobs = MiniJson.i(m.get("jobs"), 0);
        p.deposit = MiniJson.l(m.get("deposit"), 0L);
        p.loan = MiniJson.l(m.get("loan"), 0L);
        p.shownX = p.x;
        p.shownZ = p.z;
        p.shownYaw = p.yaw;
        return p;
    }

    private static int[] rgb(Object o, int[] fallback) {
        List<Object> list = MiniJson.asArray(o);
        if (list.size() < 3) return fallback;
        return new int[]{
                MiniJson.i(list.get(0), fallback[0]),
                MiniJson.i(list.get(1), fallback[1]),
                MiniJson.i(list.get(2), fallback[2])
        };
    }

    /** 역할 이름 — 화면·자산표에 쓴다. */
    public String roleLabel() {
        if ("referee".equals(role)) return "심판";
        if ("merchant".equals(role)) return "상인";
        if ("banker".equals(role)) return "은행장";
        return "";
    }

    /** 만 원 단위 짧은 금액 — "1,024만" / "9,800원" */
    public static String won(long money) {
        long m = Math.max(0L, money);
        if (m >= 10000L) {
            long man = Math.round(m / 10000.0);
            return String.format(java.util.Locale.KOREA, "%,d만", man);
        }
        return String.format(java.util.Locale.KOREA, "%,d원", m);
    }

    /** 전적 — "3승/5전" 또는 "—" */
    public String record() {
        return races > 0 ? (wins + "승/" + races + "전") : "—";
    }

    /** 살림 한 줄: "💰 1,024만 · 저택 · 부스터 · 3승/5전" */
    public String walletLine() {
        String s = "💰 " + won(money) + " · " + houseName + " · " + gearName + " · " + record();
        if (deposit > 0) s += " · 예금 " + won(deposit);
        if (loan > 0) s += " · 빚 " + won(loan);
        return s;
    }

    /** 선택 정보 한 줄: "모모 · 다정형 · 위로·조금 · 단짝 코코" */
    public String describe() {
        String s = name + " · " + personality + " · " + state.name;
        if (atHome) {
            s += " · 보금자리에서 쉬는 중";
        }
        if (friend != null && !friend.isEmpty() && !friend.equals("-")) {
            s += " · 단짝 " + friend;
        }
        return s;
    }

    /** 자산표 한 줄 — 목록 다이얼로그에서 쓴다. */
    public String assetRow() {
        String badge = roleLabel();
        String who = badge.isEmpty() ? name : badge + " " + name;
        return who + "   " + won(money) + "   " + houseName + " · " + gearName + " · " + record();
    }

    /** 자산표 전체(정렬: 자산 많은 순). */
    public static List<String> assetTable(List<WorldPet> pets) {
        List<WorldPet> sorted = new ArrayList<>(pets);
        sorted.sort((a, b) -> Long.compare(b.worth, a.worth));
        List<String> out = new ArrayList<>();
        for (WorldPet p : sorted) {
            out.add(p.assetRow());
        }
        return out;
    }
}
