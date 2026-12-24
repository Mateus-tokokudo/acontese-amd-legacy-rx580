/* A libstdc++ estática pede __isoc23_strtoul (glibc 2.38); aqui ela vira o strtoul de sempre. */
#include "glibc_antiga.h"
#include <stdlib.h>
__attribute__((visibility("hidden"))) unsigned long
__isoc23_strtoul(const char *n, char **fim, int base)
{
   return strtoul(n, fim, base);
}
