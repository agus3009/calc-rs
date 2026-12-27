# calc-rs
calculadora para Android con mejoras adaptada al uso en Venezuela 

## APK con firma temporal

El workflow **Build Android APK** genera y publica el artefacto `calc-expressive-apk` con una firma de depuración temporal. No requiere secretos de firma y permite instalar el APK. La clave temporal cambia entre ejecuciones, por lo que hay que desinstalar la versión anterior antes de instalar una nueva. Más adelante se puede configurar una clave de publicación permanente para conservar las actualizaciones.
