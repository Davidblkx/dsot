# Code that is used from native code or by reflection, which R8 cannot see.

# JNA. Its native part looks up classes, fields and methods by name.
-keep class com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.** { public *; }
-dontwarn java.awt.**

# The bindings of crates/ffi: JNA maps their functions and structures by name.
-keep class pt.davidpires.dsot.ffi.** { *; }

# Called by, and calling into, crates/ffi/src/android.rs.
-keep class pt.davidpires.dsot.data.NativeSetup { *; }
-keep class org.rustls.platformverifier.** { *; }

# JNA reads the order of fields from annotations. kotlinx.serialization is only
# used for plain JSON values, and brings its own rules for everything else.
-keepattributes RuntimeVisibleAnnotations,AnnotationDefault,InnerClasses,Signature
