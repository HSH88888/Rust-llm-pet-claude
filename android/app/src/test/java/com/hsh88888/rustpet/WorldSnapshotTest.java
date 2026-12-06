package com.hsh88888.rustpet;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class WorldSnapshotTest {

    private static final String WORLD = "{\"ok\":true,\"version\":\"1.0.1\",\"tick\":12,"
            + "\"clock\":34.5,\"selected\":1,\"summary\":\"10마리 생활 중 · 가장 신난 펫: 루루\","
            + "\"pets\":["
            + "{\"id\":0,\"name\":\"모모\",\"personality\":\"다정형\",\"key\":\"caring\","
            + "\"color\":[255,172,196],\"accent\":[255,232,240],\"x\":0.5,\"y\":0.02,\"z\":-0.4,"
            + "\"yaw\":1.2,\"energy\":0.8,\"confidence\":0.55,\"friend\":\"코코\",\"friendAffinity\":0.62,"
            + "\"hint\":\"코코를 토닥여 줬어요\",\"state\":{\"id\":85,\"name\":\"위로·조금\","
            + "\"emotion\":\"위로\",\"variant\":\"조금\",\"color\":[255,176,132],"
            + "\"accent\":[255,225,200],\"bg\":[255,243,234],"
            + "\"face\":{\"eye\":\"closed\",\"eyeSize\":1.0,\"eyeTilt\":0,\"eyeGap\":1,"
            + "\"mouth\":\"smile\",\"mouthOpen\":0.2,\"mouthWidth\":1,\"cheek\":\"blush\","
            + "\"effect\":\"heart\",\"effectCount\":2,\"ear\":\"droop\",\"earAngle\":16,"
            + "\"tail\":\"curl\",\"tailWag\":0.3,\"paw\":0.15},"
            + "\"motion\":{\"bounce\":0.1,\"tremor\":0,\"breathHz\":0.65,\"ripple\":0.35,"
            + "\"tilt\":0,\"spin\":0,\"blinkRate\":0.35}}},"
            + "{\"id\":1,\"name\":\"루루\",\"personality\":\"활발형\",\"key\":\"lively\","
            + "\"color\":[255,168,88],\"accent\":[255,226,170],\"x\":-0.7,\"y\":0.05,\"z\":0.3,"
            + "\"yaw\":-2.1,\"energy\":0.6,\"confidence\":0.7,\"friend\":\"모모\",\"friendAffinity\":0.4,"
            + "\"hint\":\"루루는 신남·많이예요\",\"state\":{\"id\":30,\"name\":\"신남·많이\","
            + "\"emotion\":\"신남\",\"variant\":\"많이\",\"color\":[198,226,88],"
            + "\"accent\":[242,251,188],\"bg\":[247,252,230],"
            + "\"face\":{\"eye\":\"wide\",\"eyeSize\":1.4,\"eyeTilt\":0,\"eyeGap\":1.05,"
            + "\"mouth\":\"grin\",\"mouthOpen\":0.7,\"mouthWidth\":1.1,\"cheek\":\"blush\","
            + "\"effect\":\"note\",\"effectCount\":4,\"ear\":\"twitch\",\"earAngle\":34,"
            + "\"tail\":\"wag\",\"tailWag\":0.9,\"paw\":0.8},"
            + "\"motion\":{\"bounce\":0.75,\"tremor\":0.05,\"breathHz\":2.0,\"ripple\":0.6,"
            + "\"tilt\":0,\"spin\":0,\"blinkRate\":1.6}}}],"
            + "\"log\":[{\"tick\":12,\"a\":0,\"b\":2,\"text\":\"모모가 코코를 토닥여 줬어요\"}],"
            + "\"paramCount\":64248}";

    @Test
    public void parsesTenPetWorldShape() {
        WorldSnapshot w = WorldSnapshot.parse(WORLD);
        assertTrue(w.ok);
        assertEquals(12, w.tick);
        assertEquals(34.5f, w.clock, 1e-4f);
        assertEquals(1, w.selected);
        assertEquals(2, w.pets.size());
        assertEquals("10마리 생활 중 · 가장 신난 펫: 루루", w.summary);
        assertEquals("모모가 코코를 토닥여 줬어요", w.lastLog());
    }

    @Test
    public void parsesPetPositionAndPersonality() {
        WorldSnapshot w = WorldSnapshot.parse(WORLD);
        WorldPet p = w.pet(0);
        assertEquals("모모", p.name);
        assertEquals("다정형", p.personality);
        assertEquals("caring", p.key);
        assertEquals(0.5f, p.x, 1e-5f);
        assertEquals(-0.4f, p.z, 1e-5f);
        assertEquals(0.8f, p.energy, 1e-5f);
        assertEquals("코코", p.friend);
        assertEquals(0.62f, p.friendAffinity, 1e-5f);
        assertEquals(p.x, p.shownX, 1e-5f);
    }

    @Test
    public void parsesStateWithAnimalParts() {
        WorldSnapshot w = WorldSnapshot.parse(WORLD);
        PetState s = w.pet(0).state;
        assertEquals(85, s.id);
        assertEquals("위로·조금", s.name);
        assertEquals("closed", s.eye);
        assertEquals("droop", s.ear);
        assertEquals(16f, s.earAngle, 1e-5f);
        assertEquals("curl", s.tail);
        assertEquals(0.3f, s.tailWag, 1e-5f);
        assertEquals(0.15f, s.paw, 1e-5f);
        assertEquals(255, s.color[0]);
        assertEquals(226, w.pet(1).accent[1]);
    }

    @Test
    public void describeShowsNamePersonalityStateAndFriend() {
        WorldSnapshot w = WorldSnapshot.parse(WORLD);
        assertEquals("모모 · 다정형 · 위로·조금 · 단짝 코코", w.pet(0).describe());
    }

    @Test
    public void parsesHomeAndRestingState() {
        WorldSnapshot w = WorldSnapshot.parse("{\"ok\":true,\"pets\":[{\"id\":9,\"name\":\"포포\","
                + "\"homeX\":-2.44,\"homeZ\":7.51,\"atHome\":true}]}");
        WorldPet p = w.pet(0);
        assertEquals(-2.44f, p.homeX, 1e-4f);
        assertEquals(7.51f, p.homeZ, 1e-4f);
        assertTrue(p.atHome);
        assertTrue(p.describe().contains("보금자리에서 쉬는 중"));
        WorldSnapshot idle = WorldSnapshot.parse("{\"ok\":true,\"pets\":[{\"id\":0}]}");
        assertFalse(idle.pet(0).atHome);
        assertFalse(idle.pet(0).describe().contains("보금자리"));
    }

    // ---------------------------------------------------------------- v1.3.0 경제

    private static final String ECONOMY = "{\"ok\":true,\"tick\":40,\"selected\":10,"
            + "\"summary\":\"12마리 생활 중\",\"totalWorth\":133600000,\"racesRun\":6,"
            + "\"shop\":{\"visits\":19,\"revenue\":27100000},"
            + "\"race\":{\"seq\":7,\"phase\":\"run\",\"aId\":3,\"bId\":5,\"aName\":\"보리\",\"bName\":\"토토\","
            + "\"stake\":500000,\"progressA\":0.28,\"progressB\":0.24,\"note\":\"보리 28% · 토토 24%\","
            + "\"winnerId\":-1,\"bets\":[{\"who\":0,\"name\":\"모모\",\"on\":0,\"amount\":100000}]},"
            + "\"pets\":["
            + "{\"id\":3,\"name\":\"보리\",\"role\":\"villager\",\"money\":4900000,\"worth\":9150000,"
            + "\"house\":3,\"houseName\":\"정원집\",\"gear\":2,\"gearName\":\"터보칩\","
            + "\"wins\":2,\"races\":5,\"jobs\":1,\"mode\":\"shop\"},"
            + "{\"id\":10,\"name\":\"휘슬\",\"role\":\"referee\",\"money\":2545000,\"worth\":2545000,"
            + "\"house\":1,\"houseName\":\"오두막\",\"gear\":0,\"gearName\":\"없음\",\"wins\":0,\"races\":0},"
            + "{\"id\":11,\"name\":\"장돌\",\"role\":\"merchant\",\"money\":31100000,\"worth\":31100000,"
            + "\"house\":1,\"houseName\":\"오두막\",\"gear\":0,\"gearName\":\"없음\",\"wins\":0,\"races\":0}"
            + "]}";

    @Test
    public void parsesRobsWalletHouseGearAndRecord() {
        WorldSnapshot w = WorldSnapshot.parse(ECONOMY);
        WorldPet bori = w.byId(3);
        assertEquals(4_900_000L, bori.money);
        assertEquals(9_150_000L, bori.worth);
        assertEquals(3, bori.house);
        assertEquals("정원집", bori.houseName);
        assertEquals(2, bori.gear);
        assertEquals("터보칩", bori.gearName);
        assertEquals(2, bori.wins);
        assertEquals(5, bori.races);
        assertEquals(1, bori.jobs);
        assertEquals("shop", bori.mode);
        assertEquals("2승/5전", bori.record());
        assertEquals("💰 490만 · 정원집 · 터보칩 · 2승/5전", bori.walletLine());
    }

    @Test
    public void refereeAndMerchantHaveRoleLabels() {
        WorldSnapshot w = WorldSnapshot.parse(ECONOMY);
        assertEquals("심판", w.byId(10).roleLabel());
        assertEquals("상인", w.byId(11).roleLabel());
        assertEquals("", w.byId(3).roleLabel());
        assertTrue(w.byId(10).assetRow().startsWith("심판 휘슬"));
        assertEquals("상인 장돌", w.byId(11).assetRow().split("   ")[0]);
    }

    @Test
    public void assetTableIsSortedByWealth() {
        WorldSnapshot w = WorldSnapshot.parse(ECONOMY);
        java.util.List<String> rows = w.assetTable();
        assertEquals(3, rows.size());
        assertTrue(rows.get(0).startsWith("상인 장돌"));
        assertTrue(rows.get(2).startsWith("심판 휘슬"));
    }

    @Test
    public void parsesTheTrackRaceAndShopRevenue() {
        WorldSnapshot w = WorldSnapshot.parse(ECONOMY);
        assertEquals(19, w.shopVisits);
        assertEquals(27_100_000L, w.shopRevenue);
        assertEquals(6, w.racesRun);
        assertEquals(133_600_000L, w.totalWorth);
        assertNotNull(w.race);
        assertEquals("run", w.race.phase);
        assertTrue(w.race.running());
        assertEquals("보리", w.race.aName);
        assertEquals(500_000L, w.race.stake);
        assertEquals(1, w.race.bets);
        assertEquals(-1, w.race.winnerId);
        assertTrue(w.race.involves(3) && w.race.involves(5) && !w.race.involves(10));
        assertEquals("🏁 보리 vs 토토 · 판돈 50만 · 응원 1명 · 28% / 24%", w.race.line());
        assertTrue(w.economyLine().contains("경기 6회"));
        assertTrue(w.economyLine().contains("상점 매출 2,710만"));
    }

    @Test
    public void aFinishedRaceShowsTheRefereeVerdict() {
        WorldSnapshot w = WorldSnapshot.parse("{\"ok\":true,\"race\":{\"phase\":\"done\","
                + "\"aName\":\"보리\",\"bName\":\"토토\",\"winnerId\":3,"
                + "\"note\":\"보리 승! 상금 96만 · 수수료 4만\"},\"pets\":[]}");
        assertNotNull(w.race);
        assertTrue(w.race.finished());
        assertEquals("🏁 보리 승! 상금 96만 · 수수료 4만", w.race.line());
        assertNull(WorldSnapshot.parse("{\"ok\":true,\"race\":null,\"pets\":[]}").race);
    }

    @Test
    public void moneyReadsInKoreanUnits() {
        assertEquals("1,000만", WorldPet.won(10_000_000L));
        assertEquals("823만", WorldPet.won(8_234_000L));
        assertEquals("9,800원", WorldPet.won(9_800L));
        assertEquals("0원", WorldPet.won(-5L));
    }

    @Test
    public void errorJsonIsNotOk() {
        WorldSnapshot w = WorldSnapshot.parse("{\"ok\":false,\"error\":\"pet not open\"}");
        assertFalse(w.ok);
        assertEquals("pet not open", w.error);
        assertTrue(w.pets.isEmpty());
    }

    @Test
    public void missingPetFieldsFallBack() {
        WorldSnapshot w = WorldSnapshot.parse("{\"ok\":true,\"tick\":1,\"pets\":[{\"id\":3}]}");
        assertEquals(1, w.pets.size());
        WorldPet p = w.pet(0);
        assertEquals(3, p.id);
        assertEquals("", p.name);
        assertEquals(0.5f, p.energy, 1e-5f);
        assertEquals("smile", p.state.mouth);
        assertEquals("perk", p.state.ear);
    }

    @Test
    public void parsesTheFactoryBankAndBankAccounts() {
        WorldSnapshot w = WorldSnapshot.parse("{\"ok\":true,"
                + "\"factory\":{\"vault\":1680000,\"sales\":12400000,\"dividends\":6400000,\"workers\":12,\"merchant\":2720000},"
                + "\"bank\":{\"capital\":4380000,\"deposits\":2400000,\"loans\":1800000,\"interest\":126000},"
                + "\"pets\":[{\"id\":0,\"name\":\"모모\",\"deposit\":2400000,\"loan\":0,\"house\":7,"
                + "\"houseName\":\"정원집\",\"money\":7200000}]}");
        assertEquals(1_680_000L, w.factoryVault);
        assertEquals(6_400_000L, w.factoryDividends);
        assertEquals(2_720_000L, w.factoryMerchant);
        assertEquals(4_380_000L, w.bankCapital);
        assertEquals(2_400_000L, w.bankDeposits);
        assertEquals(1_800_000L, w.bankLoans);
        WorldPet p = w.pet(0);
        assertEquals(2_400_000L, p.deposit);
        assertEquals(0L, p.loan);
        assertEquals("정원집", p.houseName);
        assertTrue(p.walletLine().contains("예금 240만"));
    }

    @Test
    public void houseTiersRunToTenAndBankerHasALabel() {
        StringBuilder pets = new StringBuilder();
        for (int i = 0; i < 10; i++) {
            if (i > 0) pets.append(',');
            pets.append("{\"id\":").append(i).append(",\"house\":").append(i + 1)
                .append(",\"houseName\":\"h").append(i + 1).append("\",\"role\":\"villager\"}");
        }
        pets.append(",{\"id\":10,\"role\":\"banker\",\"name\":\"금술\"}");
        WorldSnapshot w = WorldSnapshot.parse("{\"ok\":true,\"pets\":[" + pets + "]}");
        assertEquals(11, w.pets.size());
        assertEquals(10, w.pet(9).house);
        assertEquals("은행장", w.pet(10).roleLabel());
        assertEquals("", w.pet(0).roleLabel());
    }
}
