# RF-Reverb

Efecto estéreo independiente para RackForge. Los programas de fábrica son **Estudio cercano**, **Sala cálida** y **Sala brillante**. Cada uno combina seis primeras reflexiones por trayecto estéreo con una red de ocho retardos cuyas pérdidas varían con la frecuencia.

Instalar el archivo `.rfplugin` con el administrador de plugins de RackForge y agregar RF-Reverb a la cadena de efectos del instrumento. Concert Grand lo selecciona en Sala cálida al abrir una cadena nueva de PLAY en RackForge Standard 0.1.43. **Mezcla** recorre desde señal seca hasta retorno completamente húmedo. **Duración relativa** escala los tiempos de caída del programa. Los ajustes iniciales son 32 % de mezcla y 100 % de duración.

## Compilar

Desde la raíz de este proyecto, con un toolchain Rust compatible con el SDK (1.98.0 verificado), el destino `wasm32-unknown-unknown` y `rackforge-store` disponible en el PATH, ejecutar en PowerShell:

```powershell
cargo build --locked --release --target wasm32-unknown-unknown
New-Item -ItemType Directory -Force artifacts | Out-Null
rackforge-store pack-wasm package target/wasm32-unknown-unknown/release/rf_reverb.wasm artifacts/RF-Reverb-0.1.0.rfplugin
```

El empaquetador recibe una ruta de salida nueva. La investigación acústica y el método de medición están en [investigación y diseño](docs/investigacion-y-diseno.md).

## Licencia

GNU GPL versión 2 o posterior. [Licencia](LICENSE) · [Avisos](package/NOTICE.md)
