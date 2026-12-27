package com.example.sample;

public class NativeBridge {
    static {
        System.loadLibrary("sample");
    }

    public native int nativeAdd(int a, int b);
}
