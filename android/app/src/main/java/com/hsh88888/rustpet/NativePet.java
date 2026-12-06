package com.hsh88888.rustpet;

/** 순수 러스트 두뇌(librust_pet.so)와의 JNI 경계. */
public final class NativePet {
    private static boolean loaded;
    private static String loadError = "";

    private NativePet() {
    }

    public static synchronized boolean load() {
        if (loaded) return true;
        try {
            System.loadLibrary("rust_pet");
            loaded = true;
            return true;
        } catch (UnsatisfiedLinkError e) {
            loadError = e.getMessage() == null ? e.toString() : e.getMessage();
            return false;
        }
    }

    public static boolean isLoaded() {
        return loaded;
    }

    public static String loadError() {
        return loadError;
    }

    public static native String nativeVersion();

    /** 마을 배치(집·상가·트랙·나무…)와 가슴 LED 120상태 프레임 — 러스트가 정한다. */
    public static native String nativeScene();

    public static native long nativeOpen(String dir);

    public static native String nativeReact(long handle, String text);

    public static native String nativeLearn(long handle, String text, int target);

    public static native String nativePraise(long handle, String text);

    public static native String nativeReset(long handle);

    public static native boolean nativeSave(long handle);

    public static native String nativeState(int id);

    public static native String nativeStates();

    public static native String nativeNames();

    public static native String nativeStats(long handle);

    public static native String nativeInitial(long handle);

    public static native String nativeStateName(int id);

    public static native void nativeClose(long handle);

    // ---- 3D 월드(10마리) ----
    public static native long nativeWorldOpen(String dir);

    public static native String nativeWorld(long handle);

    public static native String nativeWorldTick(long handle, float seconds);

    public static native String nativeWorldSay(long handle, String text);

    public static native String nativeWorldTeach(long handle, String text, int petIndex, int stateId);

    public static native String nativeWorldSelect(long handle, int petIndex);

    /** 집 안 보기 — 그 로봇을 골라 집으로 부른다. */
    public static native String nativeWorldVisit(long handle, int petIndex);

    public static native String nativeWorldReset(long handle);

    public static native boolean nativeWorldSave(long handle);
}
