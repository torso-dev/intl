# Consumer rules (build.gradle's consumerProguardFiles). The module is found by name through the
# TurboModule registry, and its native method is bound by JNI symbol, so keep both.
-keep class dev.torso.format.** { *; }
