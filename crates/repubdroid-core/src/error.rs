use thiserror::Error;

#[derive(Debug, Error)]
pub enum EpubError {
    #[error("El archivo no es un ZIP válido o está dañado: {0}")]
    InvalidZip(String),

    #[error("El archivo no es un EPUB válido: {0}")]
    NotAnEpub(String),

    #[error("El EPUB contiene una ruta insegura: {0}")]
    PathTraversal(String),

    #[error("El EPUB contiene una entrada duplicada: {0}")]
    DuplicateEntry(String),

    #[error("El EPUB excede los límites de seguridad: {0}")]
    ZipBomb(String),

    #[error("Este EPUB tiene protección DRM y no se puede editar: {0}")]
    DrmProtected(String),

    #[error("Este EPUB es de maquetación fija (fixed-layout); solo se admiten EPUB adaptables.")]
    FixedLayoutUnsupported,

    #[error("Falta META-INF/container.xml o no señala un archivo OPF válido.")]
    MissingContainer,

    #[error("El archivo OPF está incompleto o dañado: {0}")]
    MissingPackage(String),

    #[error("El XML/XHTML no es válido: {0}")]
    XmlError(String),

    #[error("No se encontró el bloque editable: {0}")]
    BlockNotFound(String),

    #[error("No se encontró el recurso solicitado en el EPUB: {0}")]
    ResourceNotFound(String),

    #[error("La verificación del archivo EPUB generado falló: {0}")]
    IntegrityCheckFailed(String),

    #[error("Error de lectura o escritura: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, EpubError>;
