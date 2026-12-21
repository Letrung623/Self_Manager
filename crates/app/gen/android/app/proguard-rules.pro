# Tauri loads the self-update plugin by class name and calls its @Command methods by name.
-keep class app.selfmanager.android.SelfUpdatePlugin { *; }
-keep class app.selfmanager.android.InstallArgs { *; }
