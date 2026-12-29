-keep class dev.minecraftui.android.Native { native <methods>; }
-keep interface dev.minecraftui.android.TextClipboard { *; }
-keepclassmembers class * implements dev.minecraftui.android.TextClipboard {
    java.lang.String readText();
    boolean writeText(java.lang.String);
}
