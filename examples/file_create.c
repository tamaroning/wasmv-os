#include <stdio.h>
#include <stdlib.h>

int main() {
    FILE *file = fopen("test.txt", "w"); // "w" モードで新規作成
    if (file == NULL) {
        perror("Failed to open file");
        return EXIT_FAILURE;
    }
    
    fprintf(file, "test");
    fclose(file);
    
    return EXIT_SUCCESS;
}
