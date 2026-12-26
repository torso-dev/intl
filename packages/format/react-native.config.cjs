// Autolinking for React Native apps. The Turbo Module spec's generated code ships with the package
// (`codegenConfig.includesGeneratedCode`, written by `pnpm codegen`), so point the app's CMake at
// its JNI half in android/generated instead of the build/generated/source/codegen default, which
// the Gradle plugin never fills for a library that includes its generated code.
module.exports = {
  dependency: {
    platforms: {
      android: {
        cmakeListsPath: "generated/jni/CMakeLists.txt",
      },
    },
  },
};
