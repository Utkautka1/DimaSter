//! Файлы-признаки по языкам: что лежит в папке и какие команды это добавляет.
//!
//! Ключ без `*` — файл или папка с таким именем; ключ с `*` — шаблон имён в
//! корне папки (`*.c`). В командах `{file}` и `{stem}` подставляются по каждому
//! найденному файлу, `{name}` — имя папки проекта.

pub(crate) const TABLE: &[(&str, &[&str])] = &[
    // Python
    ("Pipfile", &["pipenv install", "pipenv run python"]),
    ("environment.yml", &["conda env create -f environment.yml"]),
    (
        "manage.py",
        &[
            "python manage.py runserver",
            "python manage.py test",
            "python manage.py migrate",
        ],
    ),
    ("noxfile.py", &["nox"]),
    ("pytest.ini", &["pytest"]),
    ("requirements.txt", &["pip install -r requirements.txt"]),
    ("setup.py", &["pip install -e ."]),
    ("tox.ini", &["tox"]),
    ("uv.lock", &["uv sync", "uv run python"]),
    // JavaScript и TypeScript
    ("tsconfig.json", &["npx tsc --noEmit", "npx tsc"]),
    // C и C++
    (
        "CMakeLists.txt",
        &[
            "cmake -B build",
            "cmake --build build",
            "ctest --test-dir build",
        ],
    ),
    (
        "meson.build",
        &[
            "meson setup build",
            "meson compile -C build",
            "meson test -C build",
        ],
    ),
    ("conanfile.txt", &["conan install . --build=missing"]),
    ("conanfile.py", &["conan install . --build=missing"]),
    // Java, Kotlin, Scala
    ("pom.xml", &["mvn compile", "mvn test", "mvn package"]),
    (
        "build.gradle",
        &["gradle build", "gradle test", "gradle run"],
    ),
    (
        "build.gradle.kts",
        &["gradle build", "gradle test", "gradle run"],
    ),
    ("gradlew", &["./gradlew build", "./gradlew test"]),
    ("build.sbt", &["sbt compile", "sbt test", "sbt run"]),
    ("build.sc", &["mill compile", "mill test"]),
    ("project.scala", &["scala-cli run .", "scala-cli test ."]),
    // C#
    ("*.sln", &["dotnet build {file}", "dotnet test {file}"]),
    (
        "*.csproj",
        &["dotnet build {file}", "dotnet run --project {file}"],
    ),
    (
        "*.fsproj",
        &["dotnet build {file}", "dotnet run --project {file}"],
    ),
    // Swift и Objective-C
    ("Package.swift", &["swift build", "swift test", "swift run"]),
    ("*.xcodeproj", &["xcodebuild -project {file} -list"]),
    // PHP
    (
        "artisan",
        &[
            "php artisan serve",
            "php artisan test",
            "php artisan migrate",
        ],
    ),
    ("phpunit.xml", &["vendor/bin/phpunit"]),
    ("phpunit.xml.dist", &["vendor/bin/phpunit"]),
    // Ruby
    ("Gemfile", &["bundle install", "bundle exec rake"]),
    ("*.gemspec", &["gem build {file}"]),
    // R
    ("DESCRIPTION", &["R CMD build .", "R CMD check ."]),
    ("renv.lock", &["Rscript -e 'renv::restore()'"]),
    // Lua
    ("*.rockspec", &["luarocks make {file}", "luarocks test"]),
    (".busted", &["busted"]),
    // Shell
    // Julia
    (
        "Project.toml",
        &[
            "julia --project -e 'using Pkg; Pkg.instantiate()'",
            "julia --project -e 'using Pkg; Pkg.test()'",
        ],
    ),
    // Dart и Flutter разбирает отдельный разборщик
    // Zig
    (
        "build.zig",
        &["zig build", "zig build run", "zig build test"],
    ),
    // Perl
    ("Makefile.PL", &["perl Makefile.PL", "make test"]),
    ("cpanfile", &["cpanm --installdeps ."]),
    ("dist.ini", &["dzil build", "dzil test"]),
    // Haskell
    ("*.cabal", &["cabal build", "cabal test", "cabal run"]),
    ("stack.yaml", &["stack build", "stack test", "stack run"]),
    // Solidity
    ("foundry.toml", &["forge build", "forge test", "forge fmt"]),
    (
        "hardhat.config.js",
        &["npx hardhat compile", "npx hardhat test"],
    ),
    (
        "hardhat.config.ts",
        &["npx hardhat compile", "npx hardhat test"],
    ),
    (
        "truffle-config.js",
        &["npx truffle compile", "npx truffle test"],
    ),
    // Fortran
    ("fpm.toml", &["fpm build", "fpm test", "fpm run"]),
    // SQL и миграции
    (
        "alembic.ini",
        &["alembic upgrade head", "alembic revision --autogenerate"],
    ),
    ("flyway.conf", &["flyway migrate", "flyway info"]),
    (
        "prisma/schema.prisma",
        &["npx prisma migrate dev", "npx prisma studio"],
    ),
    ("sqlc.yaml", &["sqlc generate"]),
    // Docker
    (
        "Dockerfile",
        &["docker build -t {name} .", "docker run --rm -it {name}"],
    ),
    ("Containerfile", &["podman build -t {name} ."]),
    ("docker-bake.hcl", &["docker buildx bake"]),
    // Go: go.mod разбирает свой разборщик
    ("go.work", &["go work sync"]),
    (".goreleaser.yaml", &["goreleaser build --snapshot --clean"]),
];

/// Отдельные файлы без проекта: показываются, только если в папке не нашлось
/// ни одной команды проекта, и не больше `project.loose_max` на шаблон.
pub(crate) const LOOSE: &[(&str, &[&str])] = &[
    ("*.py", &["python {file}"]),
    ("*.js", &["node {file}"]),
    ("*.c", &["gcc -Wall -Wextra -o main *.c"]),
    ("*.cpp", &["g++ -Wall -Wextra -std=c++20 -o main *.cpp"]),
    ("*.cc", &["g++ -Wall -Wextra -std=c++20 -o main *.cc"]),
    ("*.java", &["javac *.java"]),
    ("*.kt", &["kotlinc *.kt -include-runtime -d main.jar"]),
    ("*.scala", &["scala-cli run ."]),
    ("*.swift", &["swiftc -o main *.swift"]),
    ("*.php", &["php {file}"]),
    ("*.rb", &["ruby {file}"]),
    ("*.R", &["Rscript {file}"]),
    ("*.Rmd", &["Rscript -e 'rmarkdown::render(\"{file}\")'"]),
    ("*.lua", &["lua {file}"]),
    ("*.sh", &["bash {file}", "shellcheck *.sh"]),
    ("*.bash", &["bash {file}"]),
    ("*.jl", &["julia {file}"]),
    ("*.pl", &["perl {file}"]),
    ("*.hs", &["runghc {file}"]),
    ("*.sol", &["solc --bin --abi {file}"]),
    // ассемблер
    (
        "*.asm",
        &["nasm -f elf64 {file} -o {stem}.o && ld {stem}.o -o {stem}"],
    ),
    ("*.s", &["gcc -o {stem} {file}"]),
    ("*.S", &["gcc -o {stem} {file}"]),
    ("*.f90", &["gfortran -O2 -o main *.f90"]),
    ("*.f95", &["gfortran -O2 -o main *.f95"]),
    ("*.f", &["gfortran -O2 -o main *.f"]),
    ("*.sql", &["psql -f {file}"]),
];
