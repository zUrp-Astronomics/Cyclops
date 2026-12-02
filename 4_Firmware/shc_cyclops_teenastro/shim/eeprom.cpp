// The ESP8266's EEPROM, in a file (see EEPROM.h).
//
// commit() replaces the file atomically and durably: the bytes into `<file>.new`, synced, renamed
// over the file, then the directory synced — without it, the rename can be lost at a power cut, and
// the previous EEPROM come back (a valid state, but a setting the user had just committed gone
// without a word). Any step that fails is said, and commit() returns false: the file is then the
// previous one or the new one, never a mix, and `<file>.new` is removed if the rename did not happen.

#include <EEPROM.h>

#include "../src/journal.h"

#include <cerrno>
#include <cstdio>
#include <cstring>
#include <fcntl.h>
#include <unistd.h>

EEPROMClass EEPROM;

namespace
{

/// The directory of `path`: what precedes its last '/', "/" for a file at the root, "." for a
/// bare name.
std::string directoryOf(const std::string &path)
{
  const std::size_t slash = path.rfind('/');
  if (slash == std::string::npos)
    return ".";
  return slash == 0 ? "/" : path.substr(0, slash);
}

} // namespace

void EEPROMClass::begin(size_t size)
{
  m_size = size > CAPACITY ? CAPACITY : size;
  std::memset(m_data, 0, sizeof(m_data));
  FILE *f = std::fopen(m_path.c_str(), "rb");
  if (f == nullptr)
  {
    // A new card (EEPROM.h): zeros, but a visible contrast.
    if ((size_t)CONTRAST_ADDRESS < m_size)
      m_data[CONTRAST_ADDRESS] = FRESH_CONTRAST;
    journal::out("shc: EEPROM %s: no file yet, %zu bytes of zeros but the contrast, %d", m_path.c_str(), m_size,
                 (int)FRESH_CONTRAST);
    return;
  }
  const size_t n = std::fread(m_data, 1, m_size, f);
  std::fclose(f);
  journal::out("shc: EEPROM %s: %zu bytes read", m_path.c_str(), n);
}

bool EEPROMClass::commit()
{
  if (m_size == 0)
    return false;
  const std::string tmp = m_path + ".new";
  FILE *f = std::fopen(tmp.c_str(), "wb");
  if (f == nullptr)
  {
    journal::err("shc: EEPROM: cannot write %s: %s; not committed", tmp.c_str(), std::strerror(errno));
    return false;
  }
  const bool written = std::fwrite(m_data, 1, m_size, f) == m_size && std::fflush(f) == 0 && fsync(fileno(f)) == 0;
  const int writeError = errno;
  std::fclose(f);
  if (!written)
  {
    journal::err("shc: EEPROM: cannot write %s: %s; not committed", tmp.c_str(), std::strerror(writeError));
    std::remove(tmp.c_str());
    return false;
  }
  if (std::rename(tmp.c_str(), m_path.c_str()) != 0)
  {
    journal::err("shc: EEPROM: cannot replace %s: %s; not committed", m_path.c_str(), std::strerror(errno));
    std::remove(tmp.c_str());
    return false;
  }
  const std::string dir = directoryOf(m_path);
  const int d = ::open(dir.c_str(), O_RDONLY | O_DIRECTORY | O_CLOEXEC);
  const bool synced = d >= 0 && fsync(d) == 0;
  const int syncError = errno;
  if (d >= 0)
    ::close(d);
  if (!synced)
  {
    journal::err("shc: EEPROM: %s replaced, but its directory %s not synced: %s; a power cut may bring the "
                 "previous EEPROM back", m_path.c_str(), dir.c_str(), std::strerror(syncError));
    return false;
  }
  return true;
}
