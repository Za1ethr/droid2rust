package com.example.sample;

public final class MathUtils {
    private MathUtils() {}

    public static int add(int a, int b) {
        return a + b;
    }

    public static long factorial(int n) {
        long r = 1;
        for (int i = 2; i <= n; i++) {
            r *= i;
        }
        return r;
    }
}
