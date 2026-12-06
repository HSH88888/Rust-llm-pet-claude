package com.hsh88888.rustpet;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * nativeWorld* 가 돌려준 월드 한 장면 — 로봇 12마리(마을 10 + 심판 + 상인) +
 * 최근 교류 로그 + 지금 벌어지는 트랙 내기 + 상점 매출.
 */
public final class WorldSnapshot {
    public boolean ok;
    public String error = "";
    public long tick;
    public float clock;
    public int selected;
    public String summary = "";
    public final List<WorldPet> pets = new ArrayList<>();
    public final List<String> log = new ArrayList<>();
    /** 지금 벌어지고 있는 로봇 신호 대화들 */
    public final List<Talk> talk = new ArrayList<>();

    // ---- 경제 (v1.3.0)
    /** 트랙 내기(없으면 null) */
    public RaceState race;
    public int shopVisits;
    public long shopRevenue;
    public int racesRun;
    public long totalWorth;
    /** v1.4.2 — 협동조합 공장 금고·배당·상인 수수료 */
    public long factoryVault;
    public long factoryDividends;
    public long factoryMerchant;
    /** v1.4.2 — 마을 은행 자본·예금·대출 */
    public long bankCapital;
    public long bankDeposits;
    public long bankLoans;

    public static WorldSnapshot parse(String json) {
        WorldSnapshot w = new WorldSnapshot();
        Map<String, Object> m = MiniJson.asObject(MiniJson.parse(json));
        w.ok = MiniJson.bool(m.get("ok"), false);
        w.error = MiniJson.str(m.get("error"), "");
        if (!w.ok) return w;
        w.tick = MiniJson.l(m.get("tick"), 0L);
        w.clock = MiniJson.f(m.get("clock"), 0f);
        w.selected = MiniJson.i(m.get("selected"), 0);
        w.summary = MiniJson.str(m.get("summary"), "");
        for (Object o : MiniJson.asArray(m.get("pets"))) {
            w.pets.add(WorldPet.parse(o));
        }
        for (Object o : MiniJson.asArray(m.get("log"))) {
            Map<String, Object> l = MiniJson.asObject(o);
            w.log.add(MiniJson.str(l.get("text"), ""));
        }
        for (Object o : MiniJson.asArray(m.get("talk"))) {
            w.talk.add(Talk.parse(o));
        }
        Object race = m.get("race");
        w.race = race instanceof Map ? RaceState.parse(race) : null;
        Map<String, Object> shop = MiniJson.asObject(m.get("shop"));
        w.shopVisits = MiniJson.i(shop.get("visits"), 0);
        w.shopRevenue = MiniJson.l(shop.get("revenue"), 0L);
        w.racesRun = MiniJson.i(m.get("racesRun"), 0);
        w.totalWorth = MiniJson.l(m.get("totalWorth"), 0L);
        Map<String, Object> fac = MiniJson.asObject(m.get("factory"));
        w.factoryVault = MiniJson.l(fac.get("vault"), 0L);
        w.factoryDividends = MiniJson.l(fac.get("dividends"), 0L);
        w.factoryMerchant = MiniJson.l(fac.get("merchant"), 0L);
        Map<String, Object> bank = MiniJson.asObject(m.get("bank"));
        w.bankCapital = MiniJson.l(bank.get("capital"), 0L);
        w.bankDeposits = MiniJson.l(bank.get("deposits"), 0L);
        w.bankLoans = MiniJson.l(bank.get("loans"), 0L);
        return w;
    }

    /** 이 펫이 끼어 있는 지금의 신호 대화(없으면 null). */
    public Talk talkOf(int petId) {
        for (Talk t : talk) {
            if (t.involves(petId)) return t;
        }
        return null;
    }

    public WorldPet pet(int index) {
        if (pets.isEmpty()) return null;
        return pets.get(Math.max(0, Math.min(pets.size() - 1, index)));
    }

    public WorldPet byId(int id) {
        for (WorldPet p : pets) {
            if (p.id == id) return p;
        }
        return null;
    }

    public String lastLog() {
        return log.isEmpty() ? "" : log.get(log.size() - 1);
    }

    /** 자산표 한 줄들(자산 많은 순) — 10마리 + 상인 + 심판. */
    public List<String> assetTable() {
        return WorldPet.assetTable(pets);
    }

    /** 경제 한 줄 — "경기 6회 · 상점 매출 2,710만 · 💰 마을 자산 1억 3,360만" */
    public String economyLine() {
        return "경기 " + racesRun + "회 · 상점 매출 " + WorldPet.won(shopRevenue)
                + " · 마을 자산 " + WorldPet.won(totalWorth);
    }
}
