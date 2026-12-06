import com.hsh88888.rustpet.NativePet;

/**
 * PC JVM JNI 경계 시험 — 안드로이드에 올리기 전에, 같은 .so 를 실제 JDK 17 JVM 에
 * System.load() 해서 native 함수를 전부 호출한다. JNIEnv 함수 테이블 인덱스가
 * 틀리면 여기서 즉시 죽는다(그래서 이 시험이 곧 회귀 테스트다).
 */
public final class JniSmoke {
    private static int checks = 0;

    private static void ok(boolean condition, String what) {
        checks++;
        if (!condition) throw new AssertionError("실패: " + what);
        System.out.println("  OK  " + what);
    }

    private static void contains(String haystack, String needle, String what) {
        ok(haystack != null && haystack.contains(needle), what);
    }

    public static void main(String[] args) throws Exception {
        System.out.println("JNI 경계 시험 시작");
        ok(NativePet.load(), "librust_pet.so 로드");
        String dir = System.getProperty("java.io.tmpdir") + "/rustpet-jni-" + System.nanoTime();
        new java.io.File(dir).mkdirs();

        String version = NativePet.nativeVersion();
        System.out.println("version: " + version);
        contains(version, "\"ok\":true", "nativeVersion ok");
        String scene = NativePet.nativeScene();
        contains(scene, "번쩍 충전소", "nativeScene 충전소");
        contains(scene, "\"layout\":{", "nativeScene 마을 배치");
        contains(scene, "달콤 카페", "nativeScene 상가 5곳");
        contains(scene, "\"chest\":{\"w\":9", "nativeScene 가슴 LED 표");
        contains(version, "\"states\":120", "120 상태 보고");
        contains(version, "\"inputs\":656", "656 입력 차원 보고");
        contains(version, "\"hidden\":64", "64 은닉 보고");
        contains(version, "\"params\":64248", "64,248 파라미터 보고");

        long h = NativePet.nativeOpen(dir);
        ok(h != 0, "nativeOpen 핸들");

        String hello = NativePet.nativeReact(h, "안녕");
        System.out.println("안녕 -> " + hello);
        contains(hello, "\"ok\":true", "한글 문자열 왕복");
        contains(hello, "\"emotion\":\"기쁨\"", "안녕 -> 기쁨");
        contains(hello, "\"face\":{\"eye\"", "표정 파라미터 포함");
        contains(hello, "\"ear\":\"", "귀 파라미터 포함");
        contains(hello, "\"tail\":\"", "꼬리 파라미터 포함");
        contains(hello, "\"inferNs\":", "추론 시간 보고");

        String sad = NativePet.nativeReact(h, "너무 슬프고 힘들어");
        contains(sad, "\"emotion\":\"위로\"", "슬픈 말 -> 위로");
        String sleepy = NativePet.nativeReact(h, "졸려 죽겠어...");
        contains(sleepy, "\"emotion\":\"졸림\"", "졸린 말 -> 졸림");
        String curious = NativePet.nativeReact(h, "이게 뭐야?");
        contains(curious, "\"emotion\":\"호기심\"", "물음 -> 호기심");
        String hungry = NativePet.nativeReact(h, "배고파 죽겠어");
        contains(hungry, "\"emotion\":\"배고픔\"", "배고픈 말 -> 배고픔");
        String thanks = NativePet.nativeReact(h, "정말 고마워");
        contains(thanks, "\"emotion\":\"고마움\"", "고맙다는 말 -> 고마움");

        String learned = NativePet.nativeLearn(h, "블루베리 파이 먹을래", 97);
        System.out.println("가르치기 -> " + learned);
        contains(learned, "\"state\":97", "가르친 상태가 즉시 최상위");
        contains(learned, "\"name\":\"삐짐·조금\"", "가르친 이름");
        contains(learned, "\"corrections\":1", "교정 횟수 증가");
        contains(learned, "\"learned\":true", "학습된 뇌 표시");

        String again = NativePet.nativeReact(h, "블루베리 파이 먹을래");
        contains(again, "\"state\":97", "다시 들어도 가르친 반응 유지");

        String praised = NativePet.nativePraise(h, "블루베리 파이 먹을래");
        contains(praised, "\"praise\":1", "칭찬 횟수 증가");

        String stats = NativePet.nativeStats(h);
        contains(stats, "\"learnSteps\":2", "학습 스텝 누적");
        contains(stats, "\"learned\":true", "통계에 학습 표시");
        contains(stats, "\"states\":120", "통계에 120 상태");

        ok(NativePet.nativeSave(h), "nativeSave");

        String states = NativePet.nativeStates();
        int n = states.split("\"face\":\\{", -1).length - 1;
        ok(n == 120, "상태 120개 직렬화 (실제 " + n + ")");
        contains(states, "\"name\":\"기쁨·살짝\"", "상태 0 이름");
        contains(states, "\"name\":\"지침·아주\"", "상태 119 이름");

        String one = NativePet.nativeState(57);
        contains(one, "\"name\":\"멍때림·조금\"", "개별 상태 조회");
        ok("멍때림·조금".equals(NativePet.nativeStateName(57)), "상태 이름 조회");

        String names = NativePet.nativeNames();
        ok(names.split("\"id\":", -1).length - 1 == 120, "이름 목록 120개");

        // ---- 10마리 3D 월드 ----
        String world = NativePet.nativeWorld(h);
        System.out.println("world: " + world.substring(0, Math.min(200, world.length())) + "…");
        contains(world, "\"ok\":true", "nativeWorld ok");
        ok(world.split("\"personality\":", -1).length - 1 == 12, "월드에 12마리(10 + 심판 + 상인)");
        contains(world, "\"name\":\"모모\"", "다정형 모모");
        contains(world, "\"name\":\"포포\"", "먹보형 포포");
        contains(world, "\"summary\":", "월드 요약");
        ok(world.contains("\"ear\":\"") && world.contains("\"tailWag\":"), "펫별 귀·꼬리 파라미터");

        String said = NativePet.nativeWorldSay(h, "너무 졸려 죽겠어");
        contains(said, "\"ok\":true", "월드에 말 걸기");
        ok(said.split("\"personality\":", -1).length - 1 == 12, "12마리 모두 반응");

        String ticked = NativePet.nativeWorldTick(h, 3.5f);
        contains(ticked, "\"ok\":true", "월드 틱");
        ok(!ticked.contains("\"tick\":0,") , "틱 증가");

        String taught = NativePet.nativeWorldTeach(h, "블루베리 파이", 2, 97);
        contains(taught, "\"ok\":true", "한 마리에게 가르치기");
        String taughtAll = NativePet.nativeWorldTeach(h, "우주선이 착륙했어", -1, 70);
        contains(taughtAll, "\"ok\":true", "모두에게 가르치기");

        long serviceHandle = NativePet.nativeWorldOpen(dir);
        ok(serviceHandle != 0, "nativeWorldOpen (서비스용 월드 핸들)");
        contains(NativePet.nativeWorld(serviceHandle), "\"ok\":true", "서비스 핸들로 월드 조회");
        contains(NativePet.nativeWorldTick(serviceHandle, 8f), "\"ok\":true", "서비스 핸들 틱");
        NativePet.nativeClose(serviceHandle);

        String visited = NativePet.nativeWorldVisit(h, 2);
        contains(visited, "\"selected\":2", "nativeWorldVisit 고르기");
        contains(visited, "손님을 맞으러", "nativeWorldVisit 집으로 부르기");
        String picked = NativePet.nativeWorldSelect(h, 4);
        contains(picked, "\"selected\":4", "펫 선택");
        ok(NativePet.nativeWorldSave(h), "월드 저장");

        NativePet.nativeClose(h);
        ok(true, "nativeClose");

        // 새로 열면 디스크의 학습 파일과 월드를 복원한다.
        long h2 = NativePet.nativeOpen(dir);
        String restored = NativePet.nativeReact(h2, "블루베리 파이 먹을래");
        System.out.println("restored: " + restored);
        contains(restored, "\"state\":97", "저장된 학습 복원");
        String worldRestored = NativePet.nativeWorld(h2);
        ok(worldRestored.split("\"personality\":", -1).length - 1 == 12, "저장된 월드 복원");
        String reset = NativePet.nativeReset(h2);
        contains(reset, "\"ok\":true", "nativeReset");
        String afterReset = NativePet.nativeReact(h2, "블루베리 파이 먹을래");
        ok(!afterReset.contains("\"state\":97"), "초기화 후 가르친 반응 사라짐");
        String worldReset = NativePet.nativeWorldReset(h2);
        contains(worldReset, "\"ok\":true", "nativeWorldReset");
        NativePet.nativeClose(h2);

        System.out.println("JNI 경계 시험 통과: " + checks + "개 확인");
    }
}
