# Torso Intl Data

The locale data for [`@torso/format`](https://github.com/torso-dev/intl/tree/main/packages/format) and
[`@torso/intl`](https://github.com/torso-dev/intl/tree/main/packages/intl): Unicode CLDR 49, for every
locale, in one 19.4 MB file (7.6 MB gzipped).

It's a separate package so that an app has one copy, however many packages use it.

```sh
npm install @torso/intl-data
```

There's nothing to call: the packages that need it find it. On React Native, list it in the app's own
`package.json`, then run `pod install` and rebuild.

- **Browsers** download the file once, when you call `init()`. With Vite, add `@torso/intl-data` to
  `optimizeDeps.exclude`. You can also [build a smaller file](https://github.com/torso-dev/intl/blob/main/docs/format/data.md).
- **React Native** apps have the file built in. Only the parts in use are read into memory.
- **Node.js** doesn't read it, unless you use Format's WebAssembly engine: the native one has the data
  built in.

On Android, the file is read straight from the APK if it's stored uncompressed. The package asks for
that, but if your app's own settings compress it, a 19 MB copy is made the first time the app runs. To
prevent that, add this to `android/app/build.gradle`:

```groovy
android {
  androidResources {
    noCompress 'postcard'
  }
}
```

## Licence

The data is Unicode's, under the [Unicode licence](https://www.unicode.org/license.txt)
(`Unicode-3.0`). The code that finds it is under the [MIT licence](LICENSE).
