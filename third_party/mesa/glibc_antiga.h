/* Usa strtol/sscanf comuns em vez das variantes C23, que só existem na glibc 2.38 ou mais nova. */
#include <features.h>
#undef __GLIBC_USE_C23_STRTOL
#define __GLIBC_USE_C23_STRTOL 0
#undef __GLIBC_USE_C2X_STRTOL
#define __GLIBC_USE_C2X_STRTOL 0
