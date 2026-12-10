# Resource ownership

Fonts, images, icons, SVG documents, textures and native handles have explicit owners.

Resource identity and generation participate in the caches that consume them.

Resource replacement invalidates dependent observations where necessary.

External resource input is bounded.

GPU device loss invalidates incompatible resources.

Resource cleanup is explicit.

No cache or observer may indefinitely retain obsolete application instances.
