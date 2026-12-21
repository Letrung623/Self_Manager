# Tauri loads these plugins by class name and calls their @Command methods by name.
-keep class app.selfmanager.android.SelfUpdatePlugin { *; }
-keep class app.selfmanager.android.PhonePlugin { *; }
-keep class app.selfmanager.android.InstallArgs { *; }

# This build does not include proguard-android-optimize.txt, so R8 drops the
# annotations and generic signatures that Tauri plugins and Jackson read at runtime.
-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod

# ML Kit (QR scanner) creates its component registrars by reflection through their
# no-argument constructors; without these the scanner crashes the app.
-keep class * implements com.google.firebase.components.ComponentRegistrar { public <init>(); }
-keep class com.google.mlkit.** { *; }
