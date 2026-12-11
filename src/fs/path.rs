/// Имена в пути по порядку, без пустых фрагментов
pub fn components(path: &str) -> impl Iterator<Item = &str> {
    path.split('/').filter(|name| !name.is_empty())
}

/// Путь от корня
pub fn is_absolute(path: &str) -> bool {
    path.starts_with('/')
}

/// Делит путь на каталог и последнее имя
pub fn split_last(path: &str) -> (&str, &str) {
    let path = path.trim_end_matches('/');
    match path.rfind('/') {
        Some(0) => ("/", &path[1..]),
        Some(index) => (&path[0..index], &path[index + 1..]),
        None => ("", path),
    }
}

#[cfg(test)]
mod tests;
