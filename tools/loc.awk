BEGIN {
    for (i = 1; i < ARGC; i++) {
        file = ARGV[i]
        if (file ~ /^tests\//)
            group = "integration tests"
        else if (file ~ /\/tests\/|\/tests\.rs$/)
            group = "unit tests"
        else if (file ~ /^src\/kernel\//)
            group = "kernel"
        else if (file ~ /^src\/userland\//)
            group = "userland"
        else
            group = "entry"

        lines = 0
        while ((status = (getline line < file)) > 0)
            if (line !~ /^[[:space:]]*$/)
                lines++

        if (status < 0)
            exit 1

        close(file)
        printf "%s\t%d\n", group, lines
    }
    exit
}
