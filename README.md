# calc-rs
calculadora para Android con mejoras adaptada al uso en Venezuela 

## Firma e instalación del APK

El APK de Actions debe firmarse siempre con la misma clave para poder instalar
actualizaciones sobre una versión ya instalada. El APK anterior se firmaba con
una clave de depuración nueva en cada ejecución del workflow, por lo que Android
lo rechazaba al intentar actualizarlo.

Genera una clave privada local y no la subas al repositorio:

```sh
keytool -genkeypair -v \
  -keystore calc-expressive-release.p12 \
  -storetype PKCS12 \
  -alias calc-expressive \
  -keyalg RSA \
  -keysize 2048 \
  -validity 10000
```

En **Settings → Secrets and variables → Actions**, crea estos secretos del
repositorio:

- `ANDROID_KEYSTORE_BASE64`: contenido de
  `base64 < calc-expressive-release.p12 | tr -d '\n'`
- `ANDROID_KEYSTORE_PASSWORD`: contraseña del keystore
- `ANDROID_KEY_ALIAS`: `calc-expressive`
- `ANDROID_KEY_PASSWORD`: contraseña de la clave

Después de configurar los secretos, vuelve a ejecutar **Build Android APK** y
descarga el artefacto `calc-expressive-apk`. La instalación anterior, firmada
con la clave temporal, debe desinstalarse una vez antes de instalar esta nueva
versión; las siguientes actualizaciones conservarán la firma estable.
